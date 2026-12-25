//! O peer s2s roteirizado (ticket #4): a outra ponta da
//! federação no estágio P. Escuta e conecta em STARTTLS e
//! Direct TLS, autentica por SASL EXTERNAL ou dialback
//! (XEP-0220) e registra o caminho que de fato autenticou
//! cada stream. O desenho mora em `docs/peer.md`; o leitor
//! de XML e os erros nomeados seguem o padrão do agente
//! (ticket #3).

pub mod cert;

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use sha2::{Digest, Sha256};

use crate::agente::stanza::{ErroLeitura, EventoXml, LeitorXml, atributo, escapar};
use cert::{CaBancada, RegistroCert, VerificadorBancada};

/// A variante de certificado que o peer apresenta e serve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VarianteCert {
    /// EKU serverAuth + clientAuth, emitido pela CA da bancada.
    Completo,
    /// Só EKU serverAuth, emitido pela CA da bancada — a
    /// regressão do burburinho#50.
    EstiloLetsEncrypt,
    /// Autoassinado fora da CA: o cenário de recusa.
    NaoConfiavel,
}

/// O caminho que autenticou um stream — registrado sem
/// maquiagem.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaminhoAutenticacao {
    Externo,
    Dialback,
}

#[derive(Debug, Clone)]
pub struct ConfigPeer {
    pub dominio: String,
    pub dominios: Vec<String>,
    /// Segredo de dialback da instalação: entra na chave,
    /// nunca em log, erro ou relatório.
    pub segredo_dialback: String,
    pub variante: VarianteCert,
    /// Política `s2s_segura`: certificado recusado é fim de
    /// conversa, sem queda silenciosa pra outro caminho.
    pub segura: bool,
    /// Oferecer e aceitar SASL EXTERNAL. Sem ele, o caminho
    /// é o dialback.
    pub oferecer_external: bool,
    /// Registrar os endereços na `Rede` (o impostor do
    /// cenário de chave errada não se registra).
    pub registrar_na_rede: bool,
    pub timeout: Duration,
}

/// A falha nomeada de uma negociação ou de um envio.
#[derive(Debug)]
pub struct ErroPeer {
    passo: String,
    codigo: &'static str,
    condicao: Option<String>,
    evidencia: String,
}

impl ErroPeer {
    fn novo(
        passo: &str,
        codigo: &'static str,
        condicao: Option<&str>,
        evidencia: impl Into<String>,
    ) -> ErroPeer {
        ErroPeer {
            passo: passo.to_string(),
            codigo,
            condicao: condicao.map(|c| c.to_string()),
            evidencia: evidencia.into(),
        }
    }
    pub fn passo(&self) -> &str {
        &self.passo
    }
    pub fn codigo(&self) -> &'static str {
        self.codigo
    }
    pub fn condicao(&self) -> Option<&str> {
        self.condicao.as_deref()
    }
    pub fn evidencia(&self) -> &str {
        &self.evidencia
    }
}

impl std::fmt::Display for ErroPeer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} no passo {}: {}",
            self.codigo, self.passo, self.evidencia
        )
    }
}

impl std::error::Error for ErroPeer {}

/// A rede da bancada: a CA compartilhada e o mini-DNS de
/// endereços (domínio → portas do peer que o serve).
pub struct Rede {
    ca: CaBancada,
    enderecos: Mutex<HashMap<String, (u16, u16)>>,
}

impl Rede {
    pub fn nova() -> Arc<Rede> {
        Arc::new(Rede {
            ca: CaBancada::nova(),
            enderecos: Mutex::new(HashMap::new()),
        })
    }

    /// O DER da CA da bancada: a âncora que os drivers de
    /// servidor dividem com o peer quando sobem na mesma
    /// rede (é o que deixa o Prosody descartável confiar no
    /// certificado do peer e vice-versa).
    pub fn ca_der(&self) -> Vec<u8> {
        self.ca.der.clone()
    }

    /// Emite a folha de um domínio na CA da bancada, na
    /// variante pedida — a mesma emissão que o `Peer` usa
    /// pros seus próprios certificados.
    pub fn folha(
        &self,
        dominio: &str,
        variante: VarianteCert,
    ) -> (Vec<CertificateDer<'static>>, PrivateKeyDer<'static>) {
        match variante {
            VarianteCert::Completo => self.ca.folha(
                dominio,
                &[
                    rcgen::ExtendedKeyUsagePurpose::ServerAuth,
                    rcgen::ExtendedKeyUsagePurpose::ClientAuth,
                ],
            ),
            VarianteCert::EstiloLetsEncrypt => self
                .ca
                .folha(dominio, &[rcgen::ExtendedKeyUsagePurpose::ServerAuth]),
            VarianteCert::NaoConfiavel => cert::folha_autoassinada(dominio),
        }
    }

    /// Registra um servidor real (um SUT) na mini-DNS da
    /// bancada: é por este registro que a verificação de
    /// dialback de um peer encontra o autoritativo de um
    /// domínio servido por implementação de verdade —
    /// até o ticket #9 a rede só conhecia os próprios
    /// peers.
    pub fn registrar_servidor(&self, dominio: &str, starttls: u16, direta: u16) {
        self.registrar(dominio, starttls, direta);
    }

    fn registrar(&self, dominio: &str, starttls: u16, direta: u16) {
        self.enderecos
            .lock()
            .unwrap()
            .insert(dominio.to_string(), (starttls, direta));
    }

    fn endereco(&self, dominio: &str) -> Option<(u16, u16)> {
        self.enderecos.lock().unwrap().get(dominio).copied()
    }
}

// — Transporte —

struct Ligacao {
    leitor: LeitorXml<Box<dyn Read + Send>>,
    escritor: Box<dyn Write + Send>,
    soquete: Option<TcpStream>,
}

impl Ligacao {
    fn clara(sock: TcpStream) -> Ligacao {
        let leitor_sock = sock.try_clone().expect("clone");
        let reserva = sock.try_clone().expect("clone");
        Ligacao {
            leitor: LeitorXml::new(Box::new(leitor_sock)),
            escritor: Box::new(sock),
            soquete: Some(reserva),
        }
    }

    fn escrever(&mut self, s: &str) -> std::io::Result<()> {
        self.escritor.write_all(s.as_bytes())?;
        self.escritor.flush()
    }
}

type FluxoTlsServidor = rustls::StreamOwned<rustls::ServerConnection, TcpStream>;
type FluxoTlsCliente = rustls::StreamOwned<rustls::ClientConnection, TcpStream>;

/// Divide um stream TLS em leitor e escritor com donos
/// separados sobre um Mutex compartilhado (o protocolo é
/// lock-step; a contenção é a de uma chamada por vez).
macro_rules! dividir_tls {
    ($nome:ident, $tipo:ty) => {
        fn $nome(tls: $tipo) -> (Box<dyn Read + Send>, Box<dyn Write + Send>) {
            struct L(Arc<Mutex<$tipo>>);
            impl Read for L {
                fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                    self.0.lock().unwrap().read(buf)
                }
            }
            struct E(Arc<Mutex<$tipo>>);
            impl Write for E {
                fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
                    self.0.lock().unwrap().write(buf)
                }
                fn flush(&mut self) -> std::io::Result<()> {
                    self.0.lock().unwrap().flush()
                }
            }
            let c = Arc::new(Mutex::new(tls));
            (Box::new(L(Arc::clone(&c))), Box::new(E(c)))
        }
    };
}

dividir_tls!(dividir_servidor, FluxoTlsServidor);
dividir_tls!(dividir_cliente, FluxoTlsCliente);

fn provedor() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::aws_lc_rs::default_provider())
}

// — Sessão estabelecida —

struct SessaoInterna {
    remoto: String,
    caminho: CaminhoAutenticacao,
    escritor: Mutex<Box<dyn Write + Send>>,
    recebidas: Mutex<Vec<String>>,
    cv: Condvar,
}

impl SessaoInterna {
    fn enviar(&self, stanza: &str) -> Result<(), ErroPeer> {
        let mut e = self.escritor.lock().unwrap();
        e.write_all(stanza.as_bytes())
            .and_then(|_| e.flush())
            .map_err(|io| ErroPeer::novo("S5", "ERR_S2S_STREAM", None, format!("escrita: {io}")))
    }

    fn anotar(&self, stanza: String) {
        self.recebidas.lock().unwrap().push(stanza);
        self.cv.notify_all();
    }

    fn esperar(&self, timeout: Duration, pred: impl Fn(&str) -> bool) -> Option<String> {
        let limite = Instant::now() + timeout;
        let mut guard = self.recebidas.lock().unwrap();
        loop {
            if let Some(pos) = guard.iter().position(|s| pred(s)) {
                return Some(guard.remove(pos));
            }
            let agora = Instant::now();
            if agora >= limite {
                return None;
            }
            let (g, _) = self
                .cv
                .wait_timeout(guard, (limite - agora).min(Duration::from_millis(200)))
                .unwrap();
            guard = g;
        }
    }
}

/// Uma sessão s2s estabelecida e o caminho que a autenticou.
pub struct SessaoS2s {
    interna: Arc<SessaoInterna>,
    estado: Arc<Estado>,
    dominio_local: String,
    seq: Arc<AtomicU64>,
    timeout: Duration,
}

impl std::fmt::Debug for SessaoS2s {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SessaoS2s")
            .field("remoto", &self.interna.remoto)
            .field("caminho", &self.interna.caminho)
            .finish()
    }
}

impl SessaoS2s {
    pub fn caminho(&self) -> CaminhoAutenticacao {
        self.interna.caminho
    }

    pub fn enviar_mensagem(&self, para: &str, corpo: &str) -> Result<(), ErroPeer> {
        self.interna.enviar(&format!(
            "<message from='bancada@{}' to='{para}' type='chat'><body>{}</body></message>",
            self.dominio_local,
            escapar(corpo)
        ))
    }

    pub fn enviar_presenca(&self) -> Result<(), ErroPeer> {
        self.interna.enviar(&format!(
            "<presence from='bancada@{}'/>",
            self.dominio_local
        ))
    }

    /// Consulta disco#info ou disco#items ao outro lado e
    /// devolve o iq de resultado.
    pub fn consultar_disco(&self, para: &str, tipo: &str) -> Result<String, ErroPeer> {
        let ns = if tipo == "items" {
            "http://jabber.org/protocol/disco#items"
        } else {
            "http://jabber.org/protocol/disco#info"
        };
        let id = format!("disco-{}", self.seq.fetch_add(1, Ordering::SeqCst));
        self.interna.enviar(&format!(
            "<iq from='{}' to='{para}' type='get' id='{id}'><query xmlns='{ns}'/></iq>",
            self.dominio_local
        ))?;
        // A resposta NÃO volta por esta sessão: stream s2s
        // é unidirecional, e o resultado do disco viaja na
        // via contrária (a que o outro lado abre pra cá),
        // caindo na caixa compartilhada do peer — esperar
        // só nas recebidas desta sessão era o defeito que
        // a primeira medição contra um SUT de verdade
        // (e2e_xmpp_federation#9) expôs. As duas fontes são
        // consultadas: a caixa e, por via das dúvidas, as
        // recebidas da própria sessão.
        let casa = |el: &str| {
            el.contains("<iq")
                && atributo(el, "id").as_deref() == Some(id.as_str())
                && atributo(el, "type").as_deref() == Some("result")
        };
        let limite = Instant::now() + self.timeout;
        loop {
            {
                let mut caixa = self.estado.caixa.lock().unwrap();
                if let Some(pos) = caixa.iter().position(|el| casa(el)) {
                    return Ok(caixa.remove(pos));
                }
            }
            if let Some(el) = self
                .interna
                .esperar(Duration::from_millis(150), |el| casa(el))
            {
                return Ok(el);
            }
            if Instant::now() >= limite {
                return Err(ErroPeer::novo(
                    "S5",
                    "ERR_S2S_TIMEOUT",
                    None,
                    "o disco não respondeu",
                ));
            }
        }
    }
}

// — Estado do peer —

struct Estado {
    cfg: ConfigPeer,
    rede: Arc<Rede>,
    cadeia: Vec<rustls::pki_types::CertificateDer<'static>>,
    chave: rustls::pki_types::PrivateKeyDer<'static>,
    sessoes: Mutex<HashMap<String, Arc<SessaoInterna>>>,
    caminhos: Mutex<HashMap<String, CaminhoAutenticacao>>,
    caixa: Mutex<Vec<String>>,
    caixa_cv: Condvar,
    seq: Arc<AtomicU64>,
}

pub struct Peer {
    estado: Arc<Estado>,
    porta_starttls: u16,
    porta_direta: u16,
}

fn chave_dialback(segredo: &str, id: &str, de: &str, para: &str) -> String {
    let mut h = Sha256::new();
    h.update(segredo.as_bytes());
    h.update(b"|");
    h.update(id.as_bytes());
    h.update(b"|");
    h.update(de.as_bytes());
    h.update(b"|");
    h.update(para.as_bytes());
    B64.encode(h.finalize())
}

fn condicao_conhecida(xml: &str) -> Option<&'static str> {
    [
        "host-unknown",
        "remote-server-not-found",
        "remote-server-timeout",
    ]
    .into_iter()
    .find(|&c| xml.contains(c))
    .map(|v| v as _)
}

fn texto_elemento(xml: &str) -> String {
    let Some(i) = xml.find('>') else {
        return String::new();
    };
    let resto = &xml[i + 1..];
    let f = resto.find('<').unwrap_or(resto.len());
    resto[..f].trim().to_string()
}

fn dominio_de(jid: &str) -> String {
    let sem_recurso = jid.split('/').next().unwrap_or(jid);
    sem_recurso
        .split('@')
        .nth(1)
        .unwrap_or(sem_recurso)
        .to_string()
}

impl Peer {
    pub fn subir(cfg: ConfigPeer, rede: Arc<Rede>) -> Result<Peer, ErroPeer> {
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        let (cadeia, chave) = match cfg.variante {
            VarianteCert::Completo => rede.ca.folha(
                &cfg.dominio,
                &[
                    rcgen::ExtendedKeyUsagePurpose::ServerAuth,
                    rcgen::ExtendedKeyUsagePurpose::ClientAuth,
                ],
            ),
            VarianteCert::EstiloLetsEncrypt => rede
                .ca
                .folha(&cfg.dominio, &[rcgen::ExtendedKeyUsagePurpose::ServerAuth]),
            VarianteCert::NaoConfiavel => cert::folha_autoassinada(&cfg.dominio),
        };
        let l_starttls = TcpListener::bind("127.0.0.1:0")
            .map_err(|e| ErroPeer::novo("S1", "ERR_S2S_STREAM", None, format!("bind: {e}")))?;
        let l_direta = TcpListener::bind("127.0.0.1:0")
            .map_err(|e| ErroPeer::novo("S1", "ERR_S2S_STREAM", None, format!("bind: {e}")))?;
        let porta_starttls = l_starttls.local_addr().unwrap().port();
        let porta_direta = l_direta.local_addr().unwrap().port();
        if cfg.registrar_na_rede {
            for d in &cfg.dominios {
                rede.registrar(d, porta_starttls, porta_direta);
            }
        }
        let estado = Arc::new(Estado {
            cfg,
            rede,
            cadeia,
            chave,
            sessoes: Mutex::new(HashMap::new()),
            caminhos: Mutex::new(HashMap::new()),
            caixa: Mutex::new(Vec::new()),
            caixa_cv: Condvar::new(),
            seq: Arc::new(AtomicU64::new(1)),
        });
        for (listener, direta) in [(l_starttls, false), (l_direta, true)] {
            let est = Arc::clone(&estado);
            std::thread::spawn(move || {
                while let Ok((sock, _)) = listener.accept() {
                    let est2 = Arc::clone(&est);
                    std::thread::spawn(move || atender(est2, sock, direta));
                }
            });
        }
        Ok(Peer {
            estado,
            porta_starttls,
            porta_direta,
        })
    }

    pub fn porta_starttls(&self) -> u16 {
        self.porta_starttls
    }

    pub fn porta_direta(&self) -> u16 {
        self.porta_direta
    }

    /// O caminho registrado com um domínio, se algum stream
    /// com ele se estabeleceu.
    pub fn caminho_com(&self, remoto: &str) -> Option<CaminhoAutenticacao> {
        self.estado.caminhos.lock().unwrap().get(remoto).copied()
    }

    pub fn conectar(&self, remoto: &str) -> Result<SessaoS2s, ErroPeer> {
        let (starttls, _) = self.estado.rede.endereco(remoto).ok_or_else(|| {
            ErroPeer::novo(
                "S1",
                "ERR_S2S_ROTA",
                Some("remote-server-not-found"),
                format!("sem endereço na rede da bancada pra {remoto}"),
            )
        })?;
        self.conectar_em("127.0.0.1", starttls, remoto)
    }

    pub fn conectar_em(&self, host: &str, porta: u16, remoto: &str) -> Result<SessaoS2s, ErroPeer> {
        let direta = self
            .estado
            .rede
            .endereco(remoto)
            .map(|(_, d)| d == porta)
            .unwrap_or(false);
        conectar_interno(&self.estado, host, porta, remoto, direta)
    }

    /// Envia uma mensagem a um JID de outro domínio,
    /// estabelecendo a sessão se preciso. Devolve o caminho
    /// que autenticou a fronteira.
    pub fn enviar_mensagem(
        &self,
        para: &str,
        corpo: &str,
    ) -> Result<CaminhoAutenticacao, ErroPeer> {
        let dominio = dominio_de(para);
        if let Some(s) = self.estado.sessoes.lock().unwrap().get(&dominio).cloned() {
            let sessao = SessaoS2s {
                interna: s,
                estado: Arc::clone(&self.estado),
                dominio_local: self.estado.cfg.dominio.clone(),
                seq: Arc::clone(&self.estado.seq),
                timeout: self.estado.cfg.timeout,
            };
            sessao.enviar_mensagem(para, corpo)?;
            return Ok(sessao.caminho());
        }
        if self.estado.rede.endereco(&dominio).is_none() {
            return Err(ErroPeer::novo(
                "S5",
                "ERR_S2S_ROTA",
                Some("remote-server-not-found"),
                format!("nenhuma rota pra {dominio}"),
            ));
        }
        let sessao = self.conectar(&dominio)?;
        sessao.enviar_mensagem(para, corpo)?;
        Ok(sessao.caminho())
    }

    pub fn esperar_mensagem_de(&self, dominio: &str, trecho: &str) -> Result<String, ErroPeer> {
        self.esperar_na_caixa(|el| {
            el.contains("<message")
                && atributo(el, "from")
                    .map(|f| f.contains(dominio))
                    .unwrap_or(false)
                && el.contains(trecho)
        })
    }

    pub fn esperar_presenca_de(&self, dominio: &str) -> Result<String, ErroPeer> {
        self.esperar_na_caixa(|el| {
            el.contains("<presence")
                && atributo(el, "from")
                    .map(|f| f.contains(dominio))
                    .unwrap_or(false)
        })
    }

    fn esperar_na_caixa(&self, pred: impl Fn(&str) -> bool) -> Result<String, ErroPeer> {
        let limite = Instant::now() + self.estado.cfg.timeout;
        let mut guard = self.estado.caixa.lock().unwrap();
        loop {
            if let Some(pos) = guard.iter().position(|s| pred(s)) {
                return Ok(guard.remove(pos));
            }
            let agora = Instant::now();
            if agora >= limite {
                return Err(ErroPeer::novo(
                    "S5",
                    "ERR_S2S_TIMEOUT",
                    None,
                    "nada que casasse chegou na caixa",
                ));
            }
            let (g, _) = self
                .estado
                .caixa_cv
                .wait_timeout(guard, (limite - agora).min(Duration::from_millis(200)))
                .unwrap();
            guard = g;
        }
    }
}

// — Negociação —

fn erro_tls(passo: &str, e: &str) -> ErroPeer {
    let baixo = e.to_lowercase();
    if baixo.contains("alert") || baixo.contains("certificate") || baixo.contains("cert") {
        ErroPeer::novo(passo, "ERR_S2S_CERT", None, format!("TLS recusado: {e}"))
    } else {
        ErroPeer::novo(passo, "ERR_S2S_TLS", None, format!("TLS falhou: {e}"))
    }
}

/// Lê eventos até a abertura do stream ou um erro de
/// stream; devolve o cabeçalho.
fn esperar_abertura(lig: &mut Ligacao, passo: &str, timeout: Duration) -> Result<String, ErroPeer> {
    let limite = Instant::now() + timeout;
    loop {
        match lig.leitor.proximo() {
            Ok(Some(EventoXml::Abertura(a))) => return Ok(a),
            Ok(Some(EventoXml::Elemento(el))) => {
                if let Some(c) = condicao_conhecida(&el) {
                    return Err(ErroPeer::novo(
                        passo,
                        "ERR_S2S_STREAM",
                        Some(c),
                        format!("erro de stream: {el}"),
                    ));
                }
                if el.contains("stream:error") {
                    return Err(ErroPeer::novo(
                        passo,
                        "ERR_S2S_STREAM",
                        None,
                        format!("erro de stream: {el}"),
                    ));
                }
            }
            Ok(Some(EventoXml::FechoStream)) => {
                return Err(ErroPeer::novo(
                    passo,
                    "ERR_S2S_STREAM",
                    None,
                    "stream fechado",
                ));
            }
            Ok(None) => {
                return Err(ErroPeer::novo(
                    passo,
                    "ERR_S2S_STREAM",
                    None,
                    "fim do stream",
                ));
            }
            Err(ErroLeitura::Timeout) => {
                if Instant::now() > limite {
                    return Err(ErroPeer::novo(
                        passo,
                        "ERR_S2S_TIMEOUT",
                        None,
                        "sem abertura",
                    ));
                }
            }
            Err(e) => {
                let txt = format!("{e:?}");
                if txt.contains("alert") || txt.contains("Certificate") {
                    return Err(erro_tls(passo, &txt));
                }
                return Err(ErroPeer::novo(
                    passo,
                    "ERR_S2S_STREAM",
                    None,
                    format!("leitura: {e:?}"),
                ));
            }
        }
    }
}

fn esperar_elemento(
    lig: &mut Ligacao,
    passo: &str,
    timeout: Duration,
    pred: impl Fn(&str) -> bool,
) -> Result<String, ErroPeer> {
    let limite = Instant::now() + timeout;
    loop {
        match lig.leitor.proximo() {
            Ok(Some(EventoXml::Elemento(el))) => {
                if el.contains("stream:error") {
                    let cond = condicao_conhecida(&el);
                    return Err(ErroPeer::novo(
                        passo,
                        "ERR_S2S_STREAM",
                        cond,
                        format!("erro de stream: {el}"),
                    ));
                }
                if pred(&el) {
                    return Ok(el);
                }
            }
            Ok(Some(_)) => {}
            Ok(None) => {
                return Err(ErroPeer::novo(
                    passo,
                    "ERR_S2S_STREAM",
                    None,
                    "fim do stream",
                ));
            }
            Err(ErroLeitura::Timeout) => {
                if Instant::now() > limite {
                    return Err(ErroPeer::novo(
                        passo,
                        "ERR_S2S_TIMEOUT",
                        None,
                        "sem resposta",
                    ));
                }
            }
            Err(e) => {
                let txt = format!("{e:?}");
                if txt.contains("alert") || txt.contains("Certificate") {
                    return Err(erro_tls(passo, &txt));
                }
                return Err(ErroPeer::novo(
                    passo,
                    "ERR_S2S_STREAM",
                    None,
                    format!("leitura: {e:?}"),
                ));
            }
        }
    }
}

fn abrir_stream(
    lig: &mut Ligacao,
    de: &str,
    para: &str,
    passo: &str,
    timeout: Duration,
) -> Result<String, ErroPeer> {
    lig.escrever(&format!(
        "<stream:stream from='{de}' to='{para}' xmlns='jabber:server' xmlns:stream='http://etherx.jabber.org/streams' xmlns:db='jabber:server:dialback' version='1.0'>"
    ))
    .map_err(|e| ErroPeer::novo(passo, "ERR_S2S_STREAM", None, format!("escrita: {e}")))?;
    esperar_abertura(lig, passo, timeout)
}

fn subir_tls_cliente(
    estado: &Estado,
    sock: TcpStream,
    remoto: &str,
    com_cert: bool,
    passo: &str,
) -> Result<Ligacao, ErroPeer> {
    let raiz = crate::agente::conexao::raiz_de_der(&estado.rede.ca.der)
        .map_err(|e| ErroPeer::novo(passo, "ERR_S2S_TLS", None, e))?;
    let base = rustls::ClientConfig::builder_with_provider(provedor())
        .with_safe_default_protocol_versions()
        .map_err(|e| ErroPeer::novo(passo, "ERR_S2S_TLS", None, format!("{e}")))?
        .with_root_certificates(raiz);
    let config = if com_cert {
        base.with_client_auth_cert(estado.cadeia.clone(), estado.chave.clone_key())
            .map_err(|e| ErroPeer::novo(passo, "ERR_S2S_TLS", None, format!("{e}")))?
    } else {
        base.with_no_client_auth()
    };
    let nome = rustls::pki_types::ServerName::try_from(remoto.to_string())
        .map_err(|e| ErroPeer::novo(passo, "ERR_S2S_TLS", None, format!("{e}")))?;
    let conn = rustls::ClientConnection::new(Arc::new(config), nome)
        .map_err(|e| ErroPeer::novo(passo, "ERR_S2S_TLS", None, format!("{e}")))?;
    let mut tls = FluxoTlsCliente::new(conn, sock);
    let _ = tls.sock.set_read_timeout(Some(Duration::from_secs(5)));
    tls.conn
        .complete_io(&mut tls.sock)
        .map_err(|e| erro_tls(passo, &format!("{e}")))?;
    let _ = tls.sock.set_read_timeout(Some(Duration::from_millis(50)));
    let (r, w) = dividir_cliente(tls);
    Ok(Ligacao {
        leitor: LeitorXml::new(r),
        escritor: w,
        soquete: None,
    })
}

fn conectar_interno(
    estado: &Arc<Estado>,
    host: &str,
    porta: u16,
    remoto: &str,
    direta: bool,
) -> Result<SessaoS2s, ErroPeer> {
    let passo = "S1";
    let cfg = &estado.cfg;
    let sock = TcpStream::connect((host, porta)).map_err(|e| {
        ErroPeer::novo(
            passo,
            "ERR_S2S_STREAM",
            None,
            format!("TCP {host}:{porta}: {e}"),
        )
    })?;
    let _ = sock.set_read_timeout(Some(Duration::from_millis(50)));
    let _ = sock.set_nodelay(true);
    let mut lig;
    if direta {
        lig = subir_tls_cliente(estado, sock, remoto, cfg.oferecer_external, passo)?;
    } else {
        lig = Ligacao::clara(sock);
        abrir_stream(&mut lig, &cfg.dominio, remoto, passo, cfg.timeout)?;
        let features = esperar_elemento(&mut lig, passo, cfg.timeout, |el| {
            el.contains("<stream:features")
        })?;
        if !features.contains("starttls") {
            return Err(ErroPeer::novo(passo, "ERR_S2S_TLS", None, "sem STARTTLS"));
        }
        lig.escrever("<starttls xmlns='urn:ietf:params:xml:ns:xmpp-tls'/>")
            .map_err(|e| ErroPeer::novo(passo, "ERR_S2S_STREAM", None, format!("{e}")))?;
        esperar_elemento(&mut lig, passo, cfg.timeout, |el| el.contains("<proceed"))?;
        let soquete = lig
            .soquete
            .take()
            .ok_or_else(|| ErroPeer::novo(passo, "ERR_S2S_TLS", None, "socket indisponível"))?;
        lig = subir_tls_cliente(estado, soquete, remoto, cfg.oferecer_external, passo)?;
    }
    // Stream pós-TLS: é dele que sai o id pro dialback e o
    // anúncio de mecanismos.
    let cabecalho = abrir_stream(&mut lig, &cfg.dominio, remoto, "S2", cfg.timeout)?;
    let features = esperar_elemento(&mut lig, "S2", cfg.timeout, |el| {
        el.contains("<stream:features")
    })?;

    let caminho = if cfg.oferecer_external && features.contains("EXTERNAL") {
        let authzid = B64.encode(cfg.dominio.as_bytes());
        lig.escrever(&format!(
            "<auth xmlns='urn:ietf:params:xml:ns:xmpp-sasl' mechanism='EXTERNAL'>{authzid}</auth>"
        ))
        .map_err(|e| ErroPeer::novo("S3", "ERR_S2S_STREAM", None, format!("{e}")))?;
        let resp = esperar_elemento(&mut lig, "S3", cfg.timeout, |el| {
            el.contains("<success") || el.contains("<failure")
        })?;
        if resp.contains("<failure") {
            return Err(ErroPeer::novo(
                "S3",
                "ERR_S2S_STREAM",
                None,
                format!("EXTERNAL recusado: {resp}"),
            ));
        }
        abrir_stream(&mut lig, &cfg.dominio, remoto, "S3", cfg.timeout)?;
        esperar_elemento(&mut lig, "S3", cfg.timeout, |el| {
            el.contains("<stream:features")
        })?;
        CaminhoAutenticacao::Externo
    } else {
        // Dialback: a chave amarra o segredo ao id do stream
        // que o outro lado abriu.
        let id_remoto = atributo(&cabecalho, "id").unwrap_or_default();
        let chave = chave_dialback(&cfg.segredo_dialback, &id_remoto, &cfg.dominio, remoto);
        lig.escrever(&format!(
            "<db:result from='{}' to='{remoto}'>{chave}</db:result>",
            cfg.dominio
        ))
        .map_err(|e| ErroPeer::novo("S4", "ERR_S2S_STREAM", None, format!("{e}")))?;
        let resp = esperar_elemento(&mut lig, "S4", cfg.timeout, |el| {
            el.contains("<db:result") || el.contains("stream:error")
        })?;
        if !(resp.contains("<db:result") && resp.contains("type='valid'")) {
            return Err(ErroPeer::novo(
                "S4",
                "ERR_S2S_DIALBACK",
                None,
                format!("dialback não validou: {resp}"),
            ));
        }
        CaminhoAutenticacao::Dialback
    };
    let interna = estabelecer(estado, remoto, caminho, lig);
    Ok(SessaoS2s {
        interna,
        estado: Arc::clone(estado),
        dominio_local: cfg.dominio.clone(),
        seq: Arc::clone(&estado.seq),
        timeout: cfg.timeout,
    })
}

/// Registra a sessão e sobe o laço de leitura dela.
fn estabelecer(
    estado: &Arc<Estado>,
    remoto: &str,
    caminho: CaminhoAutenticacao,
    lig: Ligacao,
) -> Arc<SessaoInterna> {
    let Ligacao {
        mut leitor,
        escritor,
        ..
    } = lig;
    let interna = Arc::new(SessaoInterna {
        remoto: remoto.to_string(),
        caminho,
        escritor: Mutex::new(escritor),
        recebidas: Mutex::new(Vec::new()),
        cv: Condvar::new(),
    });
    estado
        .sessoes
        .lock()
        .unwrap()
        .insert(remoto.to_string(), Arc::clone(&interna));
    estado
        .caminhos
        .lock()
        .unwrap()
        .insert(remoto.to_string(), caminho);
    let est = Arc::clone(estado);
    let interna_loop = Arc::clone(&interna);
    std::thread::spawn(move || {
        loop {
            match leitor.proximo() {
                Ok(Some(EventoXml::Elemento(el))) => {
                    tratar_stanza(&est, &interna_loop, &el);
                }
                Ok(Some(EventoXml::FechoStream)) | Ok(None) => break,
                Ok(Some(_)) => {}
                Err(ErroLeitura::Timeout) => {}
                Err(_) => break,
            }
        }
    });
    interna
}

fn tratar_stanza(estado: &Arc<Estado>, sessao: &Arc<SessaoInterna>, el: &str) {
    sessao.anotar(el.to_string());
    // Os iq também são espelhados na caixa: a resposta de
    // uma consulta feita numa sessão chega pela via
    // contrária (stream s2s é unidirecional) e é na caixa
    // compartilhada que quem consultou a encontra. Sem
    // `return` aqui: o iq `get` de disco ainda precisa
    // cair no braço que o responde, mais abaixo.
    if el.contains("<iq") {
        estado.caixa.lock().unwrap().push(el.to_string());
        estado.caixa_cv.notify_all();
    }
    if el.contains("<message") || el.contains("<presence") {
        estado.caixa.lock().unwrap().push(el.to_string());
        estado.caixa_cv.notify_all();
        // Mensagem pra domínio que não servimos: o erro
        // volta nomeado pela mesma fronteira.
        if el.contains("<message")
            && let Some(para) = atributo(el, "to")
        {
            let destino = dominio_de(&para);
            if !estado.cfg.dominios.iter().any(|d| d == &destino) {
                let de = atributo(el, "from").unwrap_or_default();
                let id = atributo(el, "id").unwrap_or_else(|| "e1".to_string());
                let _ = sessao.enviar(&format!(
                        "<message from='{para}' to='{de}' type='error' id='{id}'><error type='cancel'><host-unknown xmlns='urn:ietf:params:xml:ns:xmpp-stanzas'/></error></message>"
                    ));
            }
        }
        return;
    }
    if el.contains("<iq") && atributo(el, "type").as_deref() == Some("get") {
        let id = atributo(el, "id").unwrap_or_else(|| "q1".to_string());
        let de = atributo(el, "from").unwrap_or_default();
        if el.contains("disco#info") {
            let _ = sessao.enviar(&format!(
                "<iq from='{}' to='{de}' type='result' id='{id}'><query xmlns='http://jabber.org/protocol/disco#info'><identity category='server' type='peer-roteirizado'/><feature var='http://jabber.org/protocol/disco#info'/><feature var='http://jabber.org/protocol/disco#items'/></query></iq>",
                estado.cfg.dominio
            ));
        } else if el.contains("disco#items") {
            let itens: String = estado
                .cfg
                .dominios
                .iter()
                .map(|d| format!("<item jid='{d}'/>"))
                .collect();
            let _ = sessao.enviar(&format!(
                "<iq from='{}' to='{de}' type='result' id='{id}'><query xmlns='http://jabber.org/protocol/disco#items'>{itens}</query></iq>",
                estado.cfg.dominio
            ));
        }
    }
}

// — Lado servidor —

fn config_servidor(
    estado: &Estado,
    registro: RegistroCert,
) -> Result<Arc<rustls::ServerConfig>, ErroPeer> {
    let verificador = VerificadorBancada::novo(estado.rede.ca.der.clone(), registro);
    let config = rustls::ServerConfig::builder_with_provider(provedor())
        .with_safe_default_protocol_versions()
        .map_err(|e| ErroPeer::novo("S1", "ERR_S2S_TLS", None, format!("{e}")))?
        .with_client_cert_verifier(Arc::new(verificador))
        .with_single_cert(estado.cadeia.clone(), estado.chave.clone_key())
        .map_err(|e| ErroPeer::novo("S1", "ERR_S2S_TLS", None, format!("{e}")))?;
    Ok(Arc::new(config))
}

fn subir_tls_servidor(
    estado: &Estado,
    sock: TcpStream,
    registro: RegistroCert,
) -> Result<Ligacao, ErroPeer> {
    let config = config_servidor(estado, registro)?;
    let conn = rustls::ServerConnection::new(config)
        .map_err(|e| ErroPeer::novo("S1", "ERR_S2S_TLS", None, format!("{e}")))?;
    let mut tls = FluxoTlsServidor::new(conn, sock);
    // Prazo folgado pro handshake (timeout curto é erro
    // fatal pro complete_io); depois volta ao curto.
    let _ = tls.sock.set_read_timeout(Some(Duration::from_secs(5)));
    tls.conn
        .complete_io(&mut tls.sock)
        .map_err(|e| erro_tls("S1", &format!("{e}")))?;
    let _ = tls.sock.set_read_timeout(Some(Duration::from_millis(50)));
    let (r, w) = dividir_servidor(tls);
    Ok(Ligacao {
        leitor: LeitorXml::new(r),
        escritor: w,
        soquete: None,
    })
}

fn enviar_header(lig: &mut Ligacao, _estado: &Estado, de: &str, para: &str, id: &str) {
    let _ = lig.escrever(&format!(
        "<stream:stream from='{de}' to='{para}' id='{id}' xmlns='jabber:server' xmlns:stream='http://etherx.jabber.org/streams' xmlns:db='jabber:server:dialback' version='1.0'>"
    ));
}

fn erro_stream(lig: &mut Ligacao, condicao: &str) {
    let _ = lig.escrever(&format!(
        "<stream:error><{condicao} xmlns='urn:ietf:params:xml:ns:xmpp-streams'/></stream:error></stream:stream>"
    ));
}

fn atender(estado: Arc<Estado>, sock: TcpStream, direta: bool) {
    let _ = sock.set_read_timeout(Some(Duration::from_millis(50)));
    let _ = sock.set_nodelay(true);
    let registro = RegistroCert::default();
    let mut lig;
    if direta {
        match subir_tls_servidor(&estado, sock, registro.clone()) {
            Ok(l) => lig = l,
            Err(_) => return,
        }
    } else {
        lig = Ligacao::clara(sock);
        // Stream em claro: o 'to' já decide o host-unknown.
        let cab = match esperar_abertura(&mut lig, "S1", estado.cfg.timeout) {
            Ok(c) => c,
            Err(_) => return,
        };
        let para = atributo(&cab, "to").unwrap_or_default();
        if !estado.cfg.dominios.iter().any(|d| d == &para) {
            enviar_header(&mut lig, &estado, &para, "", "srv0");
            erro_stream(&mut lig, "host-unknown");
            return;
        }
        enviar_header(&mut lig, &estado, &para, "", "srv1");
        let _ = lig.escrever(
            "<stream:features><starttls xmlns='urn:ietf:params:xml:ns:xmpp-tls'/></stream:features>",
        );
        if esperar_elemento(&mut lig, "S1", estado.cfg.timeout, |el| {
            el.contains("<starttls")
        })
        .is_err()
        {
            return;
        }
        let _ = lig.escrever("<proceed xmlns='urn:ietf:params:xml:ns:xmpp-tls'/>");
        let soquete = match lig.soquete.take() {
            Some(s) => s,
            None => return,
        };
        match subir_tls_servidor(&estado, soquete, registro.clone()) {
            Ok(l) => lig = l,
            Err(_) => return,
        }
    }
    // Stream pós-TLS (ou o primeiro, no Direct TLS).
    let cab = match esperar_abertura(&mut lig, "S2", estado.cfg.timeout) {
        Ok(c) => c,
        Err(_) => return,
    };
    let de_remoto = atributo(&cab, "from").unwrap_or_default();
    let para = atributo(&cab, "to").unwrap_or_default();
    if !estado.cfg.dominios.iter().any(|d| d == &para) {
        enviar_header(&mut lig, &estado, &para, &de_remoto, "srv0");
        erro_stream(&mut lig, "host-unknown");
        return;
    }
    let meu_id = format!("bancada-{}", estado.seq.fetch_add(1, Ordering::SeqCst));
    enviar_header(&mut lig, &estado, &para, &de_remoto, &meu_id);
    let mecanism = if estado.cfg.oferecer_external {
        "<mechanisms xmlns='urn:ietf:params:xml:ns:xmpp-sasl'><mechanism>EXTERNAL</mechanism></mechanisms>"
    } else {
        ""
    };
    let _ = lig.escrever(&format!("<stream:features>{mecanism}</stream:features>"));
    let primeiro = match esperar_elemento(&mut lig, "S3", estado.cfg.timeout, |_| true) {
        Ok(el) => el,
        Err(_) => return,
    };
    if primeiro.contains("<auth") && primeiro.contains("EXTERNAL") {
        // O TLS já validou a cadeia (serverAuth basta); aqui
        // conferimos o nome contra o domínio declarado.
        let folha = registro.folha.lock().unwrap().clone();
        let ok = folha
            .as_deref()
            .map(|der| cert::folha_e_do_dominio(der, &de_remoto))
            .unwrap_or(false);
        if !ok {
            let _ = lig.escrever(
                "<failure xmlns='urn:ietf:params:xml:ns:xmpp-sasl'><not-authorized/></failure>",
            );
            return;
        }
        let _ = lig.escrever("<success xmlns='urn:ietf:params:xml:ns:xmpp-sasl'/>");
        if esperar_abertura(&mut lig, "S3", estado.cfg.timeout).is_err() {
            return;
        }
        // Registra antes de responder: quando o outro lado
        // recebe as features, o caminho já consta.
        let interna = estabelecer(&estado, &de_remoto, CaminhoAutenticacao::Externo, lig);
        let _ = interna.enviar(&format!(
            "<stream:stream from='{para}' to='{de_remoto}' id='{meu_id}' xmlns='jabber:server' xmlns:stream='http://etherx.jabber.org/streams' xmlns:db='jabber:server:dialback' version='1.0'><stream:features/>"
        ));
        return;
    }
    if primeiro.contains("<db:verify") {
        // Perna de verificação: somos o autorizante; a chave
        // amarra o nosso segredo ao id e ao par de domínios.
        let id = atributo(&primeiro, "id").unwrap_or_default();
        let chave_recebida = texto_elemento(&primeiro);
        let esperada = chave_dialback(&estado.cfg.segredo_dialback, &id, &para, &de_remoto);
        let tipo = if chave_recebida == esperada {
            "valid"
        } else {
            "invalid"
        };
        let _ = lig.escrever(&format!(
            "<db:verify from='{para}' to='{de_remoto}' id='{id}' type='{tipo}'/>"
        ));
        return;
    }
    if primeiro.contains("<db:result") {
        let chave_recebida = texto_elemento(&primeiro);
        // Validar é abrir a perna de verificação ao
        // autorizante (o endereço sai da rede da bancada).
        let valido = validar_dialback(&estado, &de_remoto, &para, &meu_id, &chave_recebida);
        if valido {
            // Registra antes do 'valid': quem recebe o valid
            // já encontra o caminho registrado aqui.
            let interna = estabelecer(&estado, &de_remoto, CaminhoAutenticacao::Dialback, lig);
            let _ = interna.enviar(&format!(
                "<db:result from='{para}' to='{de_remoto}' type='valid'/>"
            ));
        } else {
            let _ = lig.escrever(&format!(
                "<db:result from='{para}' to='{de_remoto}' type='invalid'/>"
            ));
        }
    }
}

/// A perna de verificação do dialback: pergunta ao
/// autorizante, no endereço da rede, se a chave é dele.
fn validar_dialback(
    estado: &Arc<Estado>,
    autorizante: &str,
    solicitante: &str,
    id: &str,
    chave: &str,
) -> bool {
    let Some((porta, _)) = estado.rede.endereco(autorizante) else {
        return false;
    };
    let sock = match TcpStream::connect(("127.0.0.1", porta)) {
        Ok(s) => s,
        Err(_) => return false,
    };
    let _ = sock.set_read_timeout(Some(Duration::from_millis(50)));
    let mut lig = Ligacao::clara(sock);
    if abrir_stream(&mut lig, solicitante, autorizante, "S4", estado.cfg.timeout).is_err() {
        return false;
    }
    if esperar_elemento(&mut lig, "S4", estado.cfg.timeout, |el| {
        el.contains("<stream:features")
    })
    .is_err()
    {
        return false;
    }
    if lig
        .escrever("<starttls xmlns='urn:ietf:params:xml:ns:xmpp-tls'/>")
        .is_err()
    {
        return false;
    }
    if esperar_elemento(&mut lig, "S4", estado.cfg.timeout, |el| {
        el.contains("<proceed")
    })
    .is_err()
    {
        return false;
    }
    let soquete = match lig.soquete.take() {
        Some(s) => s,
        None => return false,
    };
    // A perna de verificação não apresenta certificado: ela
    // pergunta, não se autentica.
    let mut lig = match subir_tls_cliente(estado, soquete, autorizante, false, "S4") {
        Ok(l) => l,
        Err(_) => return false,
    };
    if abrir_stream(&mut lig, solicitante, autorizante, "S4", estado.cfg.timeout).is_err() {
        return false;
    }
    if lig
        .escrever(&format!(
            "<db:verify from='{solicitante}' to='{autorizante}' id='{id}'>{chave}</db:verify>"
        ))
        .is_err()
    {
        return false;
    }
    match esperar_elemento(&mut lig, "S4", estado.cfg.timeout, |el| {
        el.contains("<db:verify")
    }) {
        Ok(resp) => resp.contains("type='valid'"),
        Err(_) => false,
    }
}
