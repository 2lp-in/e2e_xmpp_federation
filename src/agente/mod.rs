//! O agente validador c2s (ticket #3): cliente XMPP cru por
//! socket, a ponta de referência do estágio P. Fala o
//! protocolo stanza a stanza — nenhuma biblioteca de cliente
//! XMPP — pras falhas medidas serem do servidor, não do
//! instrumento. A norma é a SPEC-001 (coreografia C1–C8); o
//! desenho mora em `docs/agente.md`.

pub mod conexao;
pub mod scram;
pub mod stanza;

use std::time::{Duration, Instant};

use conexao::Conexao;
use stanza::{ErroLeitura, EventoXml, atributo, corpo_tag, escapar};

/// O `from` é do JID bare pedido? Servidor real entrega
/// presença e mensagem com o JID completo (com recurso);
/// o falso da bancada usava o bare. Aceitar os dois é o
/// comportamento de cliente de verdade (achado do #6).
fn do_jid(from: &str, bare: &str) -> bool {
    from == bare || from.starts_with(&format!("{bare}/"))
}

/// Como o agente se conecta e se apresenta.
#[derive(Debug, Clone)]
pub struct ConfigConexao {
    pub host: String,
    pub porta: u16,
    pub dominio: String,
    pub usuario: String,
    pub senha: String,
    pub recurso: String,
    /// DER do certificado da CA de bancada: a única raiz em
    /// que o agente confia.
    pub ca_der: Vec<u8>,
    /// Ligar o stream management (XEP-0198) com retomada.
    pub sm: bool,
    pub timeout: Duration,
}

/// A falha de um passo, nomeada: em qual passo da coreografia
/// e com qual código estável. É a saída que o runner consome.
#[derive(Debug)]
pub struct ErroAgente {
    passo: String,
    codigo: &'static str,
    evidencia: String,
}

impl ErroAgente {
    /// Constrói um erro nomeado. Público porque a
    /// coreografia também levanta erros do agente —
    /// por exemplo, embrulhar a falha de conexão de um
    /// passo com o código dela, em vez de estourar
    /// pânico sobre o estado (ticket #35).
    pub fn novo(passo: &str, codigo: &'static str, evidencia: impl Into<String>) -> Self {
        ErroAgente {
            passo: passo.to_string(),
            codigo,
            evidencia: evidencia.into(),
        }
    }
    pub fn passo(&self) -> &str {
        &self.passo
    }
    pub fn codigo(&self) -> &'static str {
        self.codigo
    }
    pub fn evidencia(&self) -> &str {
        &self.evidencia
    }
}

impl std::fmt::Display for ErroAgente {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} no passo {}: {}",
            self.codigo, self.passo, self.evidencia
        )
    }
}

impl std::error::Error for ErroAgente {}

/// A forma de uma entrega de mensagem de JID bare
/// numa sessão com carbons (ticket #37): o original
/// direto, ou a cópia `<received>` embrulhada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntregaBare {
    Original(String),
    CarbonRecebido(String),
}

/// O resultado de uma consulta ao arquivo (C6).
#[derive(Debug)]
pub struct ArquivoMam {
    pub resultados: Vec<String>,
    pub contagem: usize,
}

pub struct Agente {
    cfg: ConfigConexao,
    con: Option<Conexao>,
    jid: String,
    caixa: Vec<String>,
    sm_id: Option<String>,
    seq: u64,
    reenviadas: Vec<String>,
}

impl std::fmt::Debug for Agente {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Agente")
            .field("jid", &self.jid)
            .field("sm_id", &self.sm_id)
            .field("na_caixa", &self.caixa.len())
            .field("conectado", &self.con.is_some())
            .finish()
    }
}

/// O `id` do `<occupant-id>` (XEP-0421) carimbado numa
/// stanza de sala, quando ele está lá: é o atributo
/// `id` do elemento, nunca o corpo — o elemento sai
/// auto-fechado do serviço.
pub fn occupant_id_de(xml: &str) -> Option<String> {
    let i = xml.find("<occupant-id")?;
    atributo(&xml[i..], "id")
}

/// Um occupant-id é opaco na régua do aceite do
/// degrau: 64 dígitos hexadecimais, sem JID legível
/// dentro — ninguém deduz o endereço real dele.
pub fn occupant_id_opaco(id: &str) -> bool {
    id.len() == 64 && id.chars().all(|c| c.is_ascii_hexdigit())
}

fn texto_elemento(xml: &str) -> String {
    let Some(i) = xml.find('>') else {
        return String::new();
    };
    let resto = &xml[i + 1..];
    let f = resto.find('<').unwrap_or(resto.len());
    resto[..f].trim().to_string()
}

impl Agente {
    /// C1: STARTTLS na porta dada, SCRAM-SHA-256, bind e,
    /// se pedido, SM ligado.
    pub fn conectar_starttls(cfg: &ConfigConexao) -> Result<Agente, ErroAgente> {
        Self::conectar(cfg, false, "C1")
    }

    /// C2: Direct TLS na porta dada, idem.
    pub fn conectar_tls_direto(cfg: &ConfigConexao) -> Result<Agente, ErroAgente> {
        Self::conectar(cfg, true, "C2")
    }

    fn conectar(cfg: &ConfigConexao, direto: bool, passo: &str) -> Result<Agente, ErroAgente> {
        let sock = conexao::conectar_tcp(&cfg.host, cfg.porta, cfg.timeout).map_err(|e| {
            ErroAgente::novo(
                passo,
                "ERR_CONEXAO",
                format!("TCP {}:{}: {e}", cfg.host, cfg.porta),
            )
        })?;
        let raiz =
            conexao::raiz_de_der(&cfg.ca_der).map_err(|e| ErroAgente::novo(passo, "ERR_TLS", e))?;
        let mut agente = Agente {
            cfg: cfg.clone(),
            con: None,
            jid: String::new(),
            caixa: Vec::new(),
            sm_id: None,
            seq: 0,
            reenviadas: Vec::new(),
        };
        if direto {
            let con = conexao::subir_tls(sock, &cfg.dominio, raiz)
                .map_err(|e| ErroAgente::novo(passo, "ERR_TLS", e))?;
            agente.con = Some(con);
        } else {
            agente.con = Some(conexao::conexao_clara(sock));
            agente.negociar_starttls(raiz, passo)?;
        }
        agente.autenticar(passo)?;
        agente.abrir_stream(passo)?;
        let features = agente.esperar_features(passo)?;
        if !features.contains("xmpp-bind") {
            return Err(ErroAgente::novo(
                passo,
                "ERR_STREAM",
                format!("features pós-auth sem bind: {features}"),
            ));
        }
        agente.fazer_bind(passo)?;
        if cfg.sm {
            agente.ligar_sm(passo)?;
        }
        Ok(agente)
    }

    /// C8, a volta: autentica numa conexão nova e retoma o
    /// stream pelo `previd`, declarando `h` stanzas
    /// confirmadas. As stanzas reenviadas ficam em
    /// `stanzas_reenviadas`.
    pub fn retomar(cfg: &ConfigConexao, previd: &str, h: u64) -> Result<Agente, ErroAgente> {
        let passo = "C8";
        let sock = conexao::conectar_tcp(&cfg.host, cfg.porta, cfg.timeout)
            .map_err(|e| ErroAgente::novo(passo, "ERR_CONEXAO", format!("TCP: {e}")))?;
        let raiz =
            conexao::raiz_de_der(&cfg.ca_der).map_err(|e| ErroAgente::novo(passo, "ERR_TLS", e))?;
        let mut agente = Agente {
            cfg: cfg.clone(),
            con: Some(conexao::conexao_clara(sock)),
            jid: format!("{}@{}/{}", cfg.usuario, cfg.dominio, cfg.recurso),
            caixa: Vec::new(),
            sm_id: None,
            seq: 0,
            reenviadas: Vec::new(),
        };
        agente.negociar_starttls(raiz, passo)?;
        agente.autenticar(passo)?;
        agente.abrir_stream(passo)?;
        agente.esperar_features(passo)?;
        agente.enviar_bruto(
            &format!("<resume xmlns='urn:xmpp:sm:3' h='{h}' previd='{previd}'/>"),
            passo,
        )?;
        let resposta = agente.esperar_elemento(passo, |el| {
            el.contains("<resumed") || el.contains("<failed")
        })?;
        if resposta.contains("<failed") {
            return Err(ErroAgente::novo(
                passo,
                "ERR_SM",
                format!("retomada recusada: {resposta}"),
            ));
        }
        if !resposta.contains("<resumed") {
            return Err(ErroAgente::novo(
                passo,
                "ERR_SM",
                format!("resposta inesperada à retomada: {resposta}"),
            ));
        }
        agente.sm_id = Some(previd.to_string());
        // As reenviadas chegam logo depois do <resumed/>; coleta
        // até um silêncio curto.
        let limite = Instant::now() + Duration::from_millis(700);
        while Instant::now() < limite {
            match agente.tentar_ler() {
                Ok(Some(el)) => {
                    if el.contains("<message") {
                        agente.reenviadas.push(el);
                    } else {
                        agente.caixa.push(el);
                    }
                }
                Ok(None) => break,
                Err(_) => break,
            }
            // Silêncio de 150ms sem nada novo encerra a coleta.
            let silencio = Instant::now() + Duration::from_millis(150);
            let mut chegou = false;
            while Instant::now() < silencio {
                if let Ok(Some(_)) = agente.tentar_ler() {
                    chegou = true;
                    break;
                }
            }
            if !chegou {
                break;
            }
        }
        Ok(agente)
    }

    /// A subida STARTTLS: abre o stream em claro, confere o
    /// anúncio, pede a subida, troca o socket pelo TLS sobre
    /// o descritor guardado. Usada pela conexão nova e pela
    /// retomada.
    fn negociar_starttls(
        &mut self,
        raiz: rustls::RootCertStore,
        passo: &str,
    ) -> Result<(), ErroAgente> {
        self.abrir_stream(passo)?;
        let features = self.esperar_features(passo)?;
        if !features.contains("starttls") {
            return Err(ErroAgente::novo(
                passo,
                "ERR_TLS",
                format!("features sem STARTTLS: {features}"),
            ));
        }
        self.enviar_bruto("<starttls xmlns='urn:ietf:params:xml:ns:xmpp-tls'/>", passo)?;
        self.esperar_elemento(passo, |el| el.contains("<proceed"))?;
        let soquete = self
            .con
            .as_mut()
            .and_then(|c| c.soquete.take())
            .ok_or_else(|| ErroAgente::novo(passo, "ERR_TLS", "socket em claro indisponível"))?;
        self.con = None;
        let con = conexao::subir_tls(soquete, &self.cfg.dominio, raiz)
            .map_err(|e| ErroAgente::novo(passo, "ERR_TLS", e))?;
        self.con = Some(con);
        Ok(())
    }

    fn autenticar(&mut self, passo: &str) -> Result<(), ErroAgente> {
        self.abrir_stream(passo)?;
        let features = self.esperar_features(passo)?;
        if !features.contains("SCRAM-SHA-256") {
            // O fallback medido do ticket #8: o Openfire
            // 5.1.2 pinado não anuncia SCRAM-SHA-256 (os
            // mecanismos dele são PLAIN, SCRAM-SHA-1,
            // CRAM-MD5, DIGEST-MD5 e SCRAM-SHA-1-PLUS).
            // PLAIN só entra aqui — depois do TLS já
            // estabelecido, que é onde todo fluxo do
            // agente autentica — e só quando SCRAM-SHA-256
            // não foi anunciado: servidor que anuncia o
            // SCRAM forte segue pelo caminho de sempre.
            if features.contains("PLAIN") {
                return self.autenticar_plain(passo);
            }
            return Err(ErroAgente::novo(
                passo,
                "ERR_SASL",
                format!("features sem SCRAM-SHA-256: {features}"),
            ));
        }
        let mut scram = scram::ScramCliente::new(&self.cfg.usuario, &self.cfg.senha);
        let primeiro = scram.primeiro();
        self.enviar_bruto(
            &format!(
                "<auth xmlns='urn:ietf:params:xml:ns:xmpp-sasl' mechanism='SCRAM-SHA-256'>{primeiro}</auth>"
            ),
            passo,
        )?;
        let challenge = self.esperar_elemento(passo, |el| {
            el.contains("<challenge") || el.contains("<failure")
        })?;
        if challenge.contains("<failure") {
            return Err(ErroAgente::novo(
                passo,
                "ERR_SASL",
                format!("SASL recusado: {challenge}"),
            ));
        }
        let resposta = scram
            .responder(&texto_elemento(&challenge))
            .map_err(|e| ErroAgente::novo(passo, "ERR_SASL", e))?;
        self.enviar_bruto(
            &format!("<response xmlns='urn:ietf:params:xml:ns:xmpp-sasl'>{resposta}</response>"),
            passo,
        )?;
        let fim = self.esperar_elemento(passo, |el| {
            el.contains("<success") || el.contains("<failure")
        })?;
        if fim.contains("<failure") {
            return Err(ErroAgente::novo(
                passo,
                "ERR_SASL",
                format!("SASL recusado: {fim}"),
            ));
        }
        let conteudo = texto_elemento(&fim);
        if !conteudo.is_empty() {
            scram
                .conferir_sucesso(&conteudo)
                .map_err(|e| ErroAgente::novo(passo, "ERR_SASL", e))?;
        }
        Ok(())
    }

    /// SASL PLAIN (RFC 4616): `authzid \0 authcid \0
    /// senha` em base64, numa tacada só. Só é chamado
    /// com o TLS já de pé (ver `autenticar`): a senha
    /// nunca cruza em claro nesta bancada.
    fn autenticar_plain(&mut self, passo: &str) -> Result<(), ErroAgente> {
        use base64::Engine;
        let carga = format!("\0{}\0{}", self.cfg.usuario, self.cfg.senha);
        let b64 = base64::engine::general_purpose::STANDARD.encode(carga.as_bytes());
        self.enviar_bruto(
            &format!(
                "<auth xmlns='urn:ietf:params:xml:ns:xmpp-sasl' mechanism='PLAIN'>{b64}</auth>"
            ),
            passo,
        )?;
        let fim = self.esperar_elemento(passo, |el| {
            el.contains("<success") || el.contains("<failure")
        })?;
        if fim.contains("<failure") {
            return Err(ErroAgente::novo(
                passo,
                "ERR_SASL",
                format!("SASL PLAIN recusado: {fim}"),
            ));
        }
        Ok(())
    }

    fn fazer_bind(&mut self, passo: &str) -> Result<(), ErroAgente> {
        let id = self.proximo_id("bind");
        self.enviar_bruto(
            &format!(
                "<iq type='set' id='{id}'><bind xmlns='urn:ietf:params:xml:ns:xmpp-bind'><resource>{}</resource></bind></iq>",
                escapar(&self.cfg.recurso)
            ),
            passo,
        )?;
        let resp = self.esperar_elemento(passo, |el| {
            el.contains("<iq") && atributo(el, "id").as_deref() == Some(id.as_str())
        })?;
        if atributo(&resp, "type").as_deref() == Some("error") {
            return Err(ErroAgente::novo(
                passo,
                "ERR_BIND",
                format!("bind recusado: {resp}"),
            ));
        }
        self.jid = corpo_tag(&resp, "jid")
            .ok_or_else(|| ErroAgente::novo(passo, "ERR_BIND", format!("bind sem jid: {resp}")))?;
        Ok(())
    }

    fn ligar_sm(&mut self, passo: &str) -> Result<(), ErroAgente> {
        self.enviar_bruto("<enable xmlns='urn:xmpp:sm:3' resume='true'/>", passo)?;
        let resp = self.esperar_elemento(passo, |el| {
            el.contains("<enabled") || el.contains("<failed")
        })?;
        if !resp.contains("<enabled") {
            return Err(ErroAgente::novo(
                passo,
                "ERR_SM",
                format!("SM recusado: {resp}"),
            ));
        }
        self.sm_id = atributo(&resp, "id");
        Ok(())
    }

    fn abrir_stream(&mut self, passo: &str) -> Result<(), ErroAgente> {
        self.enviar_bruto(
            &format!(
                "<stream:stream to='{}' xmlns='jabber:client' xmlns:stream='http://etherx.jabber.org/streams' version='1.0'>",
                self.cfg.dominio
            ),
            passo,
        )?;
        let limite = Instant::now() + self.cfg.timeout;
        loop {
            match self.tentar_ler_evento() {
                Ok(EventoXml::Abertura(_)) => return Ok(()),
                Ok(EventoXml::Elemento(el)) => {
                    self.caixa.push(el);
                }
                Ok(EventoXml::FechoStream) => {
                    return Err(ErroAgente::novo(passo, "ERR_STREAM", "stream fechado"));
                }
                Err(e) => {
                    if Instant::now() > limite {
                        return Err(e);
                    }
                }
            }
        }
    }

    fn esperar_features(&mut self, passo: &str) -> Result<String, ErroAgente> {
        self.esperar_elemento(passo, |el| el.contains("<stream:features"))
    }

    fn proximo_id(&mut self, prefixo: &str) -> String {
        self.seq += 1;
        format!("{prefixo}-{}", self.seq)
    }

    fn enviar_bruto(&mut self, s: &str, passo: &str) -> Result<(), ErroAgente> {
        let con = self
            .con
            .as_mut()
            .ok_or_else(|| ErroAgente::novo(passo, "ERR_CONEXAO", "conexão encerrada"))?;
        con.escrever(s)
            .map_err(|e| ErroAgente::novo(passo, "ERR_CONEXAO", format!("escrita: {e}")))
    }

    /// Uma tentativa curta de leitura: `Ok(Some)` com o
    /// elemento, `Ok(None)` em timeout, `Err` em falha.
    fn tentar_ler(&mut self) -> Result<Option<String>, ErroAgente> {
        match self.tentar_ler_evento() {
            Ok(EventoXml::Elemento(el)) => {
                self.auto_responder(&el);
                Ok(Some(el))
            }
            Ok(EventoXml::Abertura(_)) => Ok(None),
            Ok(EventoXml::FechoStream) => Err(ErroAgente::novo(
                "?",
                "ERR_STREAM",
                "o servidor fechou o stream",
            )),
            Err(e) => Err(e),
        }
    }

    fn tentar_ler_evento(&mut self) -> Result<EventoXml, ErroAgente> {
        let con = self
            .con
            .as_mut()
            .ok_or_else(|| ErroAgente::novo("?", "ERR_CONEXAO", "conexão encerrada"))?;
        match con.leitor.proximo() {
            Ok(Some(ev)) => Ok(ev),
            Ok(None) => Err(ErroAgente::novo("?", "ERR_CONEXAO", "fim do stream")),
            Err(ErroLeitura::Timeout) => Err(ErroAgente::novo("?", "ERR_TIMEOUT_PASSO", "timeout")),
            Err(ErroLeitura::Fim) => Err(ErroAgente::novo("?", "ERR_CONEXAO", "fim do stream")),
            Err(ErroLeitura::Io(e)) => Err(ErroAgente::novo(
                "?",
                "ERR_CONEXAO",
                format!("leitura: {e}"),
            )),
        }
    }

    fn auto_responder(&mut self, el: &str) {
        // Push de roster pede resposta; o resto a caixa guarda.
        if el.contains("<iq")
            && el.contains("jabber:iq:roster")
            && atributo(el, "type").as_deref() == Some("set")
            && let Some(id) = atributo(el, "id")
        {
            let _ = self.enviar_bruto(&format!("<iq type='result' id='{id}'/>"), "?");
        }
    }

    /// Espera um elemento que case com o predicado, guardando
    /// os demais na caixa de entrada.
    fn esperar_elemento(
        &mut self,
        passo: &str,
        pred: impl Fn(&str) -> bool,
    ) -> Result<String, ErroAgente> {
        if let Some(pos) = self.caixa.iter().position(|el| pred(el)) {
            return Ok(self.caixa.remove(pos));
        }
        let limite = Instant::now() + self.cfg.timeout;
        loop {
            match self.tentar_ler() {
                Ok(Some(el)) => {
                    if pred(&el) {
                        return Ok(el);
                    }
                    self.caixa.push(el);
                }
                Ok(None) => {}
                Err(e) => {
                    if e.codigo() == "ERR_TIMEOUT_PASSO" {
                        if Instant::now() > limite {
                            return Err(ErroAgente::novo(
                                passo,
                                "ERR_TIMEOUT_PASSO",
                                "nada que casasse chegou no prazo",
                            ));
                        }
                        std::thread::sleep(Duration::from_millis(5));
                        continue;
                    }
                    return Err(ErroAgente::novo(
                        passo,
                        e.codigo(),
                        e.evidencia().to_string(),
                    ));
                }
            }
            if Instant::now() > limite {
                return Err(ErroAgente::novo(
                    passo,
                    "ERR_TIMEOUT_PASSO",
                    "nada que casasse chegou no prazo",
                ));
            }
        }
    }

    pub fn jid(&self) -> &str {
        &self.jid
    }

    pub fn previd(&self) -> Option<&str> {
        self.sm_id.as_deref()
    }

    pub fn stanzas_reenviadas(&self) -> &[String] {
        &self.reenviadas
    }

    // — Operações da coreografia —

    pub fn anunciar_presenca(&mut self) -> Result<(), ErroAgente> {
        self.enviar_bruto("<presence/>", "C3")
    }

    /// Anuncia presença com prioridade explícita — cliente
    /// secundário se anuncia com prioridade menor (é o que
    /// faz o servidor entregar o original pro recurso
    /// principal e a cópia carbon pro secundário; achado
    /// do #6 contra o Prosody real).
    pub fn anunciar_presenca_prioridade(&mut self, prioridade: i8) -> Result<(), ErroAgente> {
        self.enviar_bruto(
            &format!("<presence><priority>{prioridade}</priority></presence>"),
            "C3",
        )
    }

    pub fn esperar_presenca(&mut self, de: &str, tipo: Option<&str>) -> Result<String, ErroAgente> {
        let de = de.to_string();
        self.esperar_elemento("C3", |el| {
            el.contains("<presence")
                && atributo(el, "from")
                    .map(|f| do_jid(&f, &de))
                    .unwrap_or(false)
                && match tipo {
                    None => atributo(el, "type").is_none(),
                    Some(t) => atributo(el, "type").as_deref() == Some(t),
                }
        })
    }

    pub fn adicionar_roster(&mut self, jid_bare: &str) -> Result<(), ErroAgente> {
        let id = self.proximo_id("roster");
        self.enviar_bruto(
            &format!(
                "<iq type='set' id='{id}'><query xmlns='jabber:iq:roster'><item jid='{jid_bare}'/></query></iq>"
            ),
            "C3",
        )?;
        self.esperar_elemento("C3", |el| {
            el.contains("<iq") && atributo(el, "id").as_deref() == Some(id.as_str())
        })?;
        self.enviar_bruto(
            &format!("<presence to='{jid_bare}' type='subscribe'/>"),
            "C3",
        )
    }

    pub fn esperar_assinatura_de(&mut self, jid_bare: &str) -> Result<String, ErroAgente> {
        let prefixo = jid_bare.to_string();
        self.esperar_elemento("C3", |el| {
            el.contains("<presence")
                && atributo(el, "type").as_deref() == Some("subscribe")
                && atributo(el, "from")
                    .map(|f| f.starts_with(&prefixo))
                    .unwrap_or(false)
        })
    }

    pub fn aprovar_assinatura(&mut self, jid_bare: &str) -> Result<(), ErroAgente> {
        self.enviar_bruto(
            &format!("<presence to='{jid_bare}' type='subscribed'/>"),
            "C3",
        )?;
        self.enviar_bruto(
            &format!("<presence to='{jid_bare}' type='subscribe'/>"),
            "C3",
        )
    }

    pub fn enviar_mensagem(&mut self, para: &str, corpo: &str) -> Result<(), ErroAgente> {
        let id = self.proximo_id("msg");
        self.enviar_bruto(
            &format!(
                "<message to='{para}' type='chat' id='{id}'><body>{}</body></message>",
                escapar(corpo)
            ),
            "C4",
        )
    }

    pub fn esperar_mensagem(&mut self, de: &str, corpo: &str) -> Result<String, ErroAgente> {
        let de = de.to_string();
        let alvo = format!("<body>{}</body>", escapar(corpo));
        self.esperar_elemento("C4", |el| {
            el.contains("<message")
                && atributo(el, "from")
                    .map(|f| do_jid(&f, &de))
                    .unwrap_or(false)
                && el.contains(&alvo)
        })
    }

    /// Espera a entrega de uma mensagem de JID bare
    /// nesta sessão e classifica a forma (ticket #37):
    /// a mensagem direta é `Original`; embrulhada em
    /// `<received>` de carbons, é `CarbonRecebido`. É a
    /// régua do C7 depois da sucessão do burburinho#68:
    /// o passo mede a forma que chegar, não presume.
    pub fn esperar_entrega_bare(&mut self, corpo: &str) -> Result<EntregaBare, ErroAgente> {
        let alvo = format!("<body>{}</body>", escapar(corpo));
        let el = self.esperar_elemento("C7", |el| el.contains("<message") && el.contains(&alvo))?;
        if el.contains("urn:xmpp:carbons:2") && el.contains("<received") {
            Ok(EntregaBare::CarbonRecebido(el))
        } else {
            Ok(EntregaBare::Original(el))
        }
    }

    pub fn esperar_carbon(&mut self, trecho: &str) -> Result<String, ErroAgente> {
        let trecho = trecho.to_string();
        self.esperar_elemento("C7", |el| {
            el.contains("<message") && el.contains("urn:xmpp:carbons:2") && el.contains(&trecho)
        })
    }

    pub fn ligar_carbons(&mut self) -> Result<(), ErroAgente> {
        let id = self.proximo_id("carbons");
        self.enviar_bruto(
            &format!("<iq type='set' id='{id}'><enable xmlns='urn:xmpp:carbons:2'/></iq>"),
            "C7",
        )?;
        let resp = self.esperar_elemento("C7", |el| {
            el.contains("<iq") && atributo(el, "id").as_deref() == Some(id.as_str())
        })?;
        if atributo(&resp, "type").as_deref() == Some("error") {
            return Err(ErroAgente::novo(
                "C7",
                "ERR_ASSERCAO",
                format!("carbons recusados: {resp}"),
            ));
        }
        Ok(())
    }

    pub fn consultar_arquivo(&mut self, com: &str) -> Result<ArquivoMam, ErroAgente> {
        let id = self.proximo_id("mam");
        self.enviar_bruto(
            &format!(
                "<iq type='set' id='{id}'><query xmlns='urn:xmpp:mam:2' queryid='{id}'><x xmlns='jabber:x:data' type='submit'><field var='FORM_TYPE' type='hidden'><value>urn:xmpp:mam:2</value></field><field var='with'><value>{com}</value></field></x></query></iq>"
            ),
            "C6",
        )?;
        let mut resultados = Vec::new();
        let limite = Instant::now() + self.cfg.timeout;
        loop {
            let el = self.esperar_elemento("C6", |el| {
                (el.contains("<message") && el.contains("urn:xmpp:mam:2"))
                    || (el.contains("<iq") && atributo(el, "id").as_deref() == Some(id.as_str()))
            })?;
            if el.contains("<message") {
                resultados.push(el);
                if Instant::now() > limite {
                    return Err(ErroAgente::novo(
                        "C6",
                        "ERR_TIMEOUT_PASSO",
                        "o <fin> do MAM não chegou",
                    ));
                }
                continue;
            }
            // É o iq: tem que trazer o <fin> com a contagem.
            let contagem = corpo_tag(&el, "count")
                .and_then(|c| c.parse::<usize>().ok())
                .ok_or_else(|| {
                    ErroAgente::novo("C6", "ERR_ASSERCAO", format!("fin do MAM ilegível: {el}"))
                })?;
            return Ok(ArquivoMam {
                resultados,
                contagem,
            });
        }
    }

    /// A descoberta de um domínio remoto pela via s2s
    /// (S1 da SPEC-001): manda `disco#info` e
    /// `disco#items` endereçados ao domínio — o servidor
    /// local roteia pela federação — e devolve os dois
    /// XML crus do resultado pra quem chamou conferir
    /// identidade e capacidades. Peça da rodada
    /// inaugural (#11): entre dois SUTs, é assim que um
    /// lado lê o anúncio do outro pelo fio de verdade.
    pub fn consultar_disco_dominio(
        &mut self,
        dominio: &str,
    ) -> Result<(String, String), ErroAgente> {
        let mut respostas = Vec::new();
        for ns in [
            "http://jabber.org/protocol/disco#info",
            "http://jabber.org/protocol/disco#items",
        ] {
            let id = self.proximo_id("disco");
            self.enviar_bruto(
                &format!("<iq type='get' id='{id}' to='{dominio}'><query xmlns='{ns}'/></iq>"),
                "S1",
            )?;
            let el = self.esperar_elemento("S1", |el| {
                el.contains("<iq") && atributo(el, "id").as_deref() == Some(id.as_str())
            })?;
            if atributo(&el, "type").as_deref() == Some("error") {
                return Err(ErroAgente::novo(
                    "S1",
                    "ERR_ASSERCAO",
                    format!("disco de {dominio} ({ns}) recusado: {el}"),
                ));
            }
            respostas.push(el);
        }
        Ok((respostas[0].clone(), respostas[1].clone()))
    }

    /// A descoberta de um serviço qualquer (o de salas,
    /// na trilha MUC): `disco#info` e `disco#items`
    /// endereçados ao JID do serviço, devolvendo os dois
    /// XML crus pra quem chamou conferir o anúncio.
    pub fn consultar_disco_servico(&mut self, alvo: &str) -> Result<(String, String), ErroAgente> {
        let mut respostas = Vec::new();
        for ns in [
            "http://jabber.org/protocol/disco#info",
            "http://jabber.org/protocol/disco#items",
        ] {
            let id = self.proximo_id("disco");
            self.enviar_bruto(
                &format!("<iq type='get' id='{id}' to='{alvo}'><query xmlns='{ns}'/></iq>"),
                "MUC1",
            )?;
            let el = self.esperar_elemento("MUC1", |el| {
                el.contains("<iq") && atributo(el, "id").as_deref() == Some(id.as_str())
            })?;
            if atributo(&el, "type").as_deref() == Some("error") {
                return Err(ErroAgente::novo(
                    "MUC1",
                    "ERR_ASSERCAO",
                    format!("disco de {alvo} ({ns}) recusado: {el}"),
                ));
            }
            respostas.push(el);
        }
        Ok((respostas[0].clone(), respostas[1].clone()))
    }

    /// Entra numa sala (XEP-0045): presença pro JID de
    /// ocupante com o elemento `muc`, e espera a
    /// autopresença que o serviço devolve — a prova de
    /// que a entrada valeu.
    pub fn entrar_sala(&mut self, sala: &str, apelido: &str) -> Result<String, ErroAgente> {
        let ocupante = format!("{sala}/{apelido}");
        self.enviar_bruto(
            &format!(
                "<presence to='{ocupante}'><x xmlns='http://jabber.org/protocol/muc'/></presence>"
            ),
            "MUC2",
        )?;
        self.esperar_elemento("MUC2", |el| {
            el.contains("<presence")
                && atributo(el, "from").as_deref() == Some(ocupante.as_str())
                && atributo(el, "type").is_none()
                && el.contains("http://jabber.org/protocol/muc#user")
        })
    }

    /// Espera a presença de um ocupante da sala (a
    /// entrada de alguém, ou a saída com
    /// `tipo = Some("unavailable")`).
    pub fn esperar_ocupante(
        &mut self,
        sala: &str,
        apelido: &str,
        tipo: Option<&str>,
    ) -> Result<String, ErroAgente> {
        let ocupante = format!("{sala}/{apelido}");
        self.esperar_elemento("MUC2", |el| {
            el.contains("<presence")
                && atributo(el, "from").as_deref() == Some(ocupante.as_str())
                && match tipo {
                    None => atributo(el, "type").is_none(),
                    Some(t) => atributo(el, "type").as_deref() == Some(t),
                }
        })
    }

    /// Sai da sala: presença unavailable pro próprio
    /// JID de ocupante, e espera o eco da saída.
    pub fn sair_sala(&mut self, sala: &str, apelido: &str) -> Result<String, ErroAgente> {
        let ocupante = format!("{sala}/{apelido}");
        self.enviar_bruto(
            &format!("<presence to='{ocupante}' type='unavailable'/>"),
            "MUC2",
        )?;
        self.esperar_elemento("MUC2", |el| {
            el.contains("<presence")
                && atributo(el, "from").as_deref() == Some(ocupante.as_str())
                && atributo(el, "type").as_deref() == Some("unavailable")
        })
    }

    /// Pede o formulário de configuração do dono
    /// (`muc#owner`) e devolve o XML da resposta.
    pub fn pedir_configuracao(&mut self, sala: &str) -> Result<String, ErroAgente> {
        let id = self.proximo_id("cfg");
        self.enviar_bruto(
            &format!(
                "<iq type='get' id='{id}' to='{sala}'><query xmlns='http://jabber.org/protocol/muc#owner'/></iq>"
            ),
            "MUC3",
        )?;
        let el = self.esperar_elemento("MUC3", |el| {
            el.contains("<iq") && atributo(el, "id").as_deref() == Some(id.as_str())
        })?;
        if atributo(&el, "type").as_deref() == Some("error") {
            return Err(ErroAgente::novo(
                "MUC3",
                "ERR_ASSERCAO",
                format!("formulário do dono recusado em {sala}: {el}"),
            ));
        }
        Ok(el)
    }

    /// Submete o formulário do dono marcando a sala
    /// como persistente (`muc#roomconfig_persistentroom`)
    /// e espera o resultado.
    pub fn tornar_persistente(&mut self, sala: &str) -> Result<String, ErroAgente> {
        let id = self.proximo_id("cfg");
        self.enviar_bruto(
            &format!(
                "<iq type='set' id='{id}' to='{sala}'><query xmlns='http://jabber.org/protocol/muc#owner'><x xmlns='jabber:x:data' type='submit'><field var='FORM_TYPE' type='hidden'><value>http://jabber.org/protocol/muc#roomconfig</value></field><field var='muc#roomconfig_persistentroom'><value>1</value></field></x></query></iq>"
            ),
            "MUC3",
        )?;
        let el = self.esperar_elemento("MUC3", |el| {
            el.contains("<iq") && atributo(el, "id").as_deref() == Some(id.as_str())
        })?;
        if atributo(&el, "type").as_deref() == Some("error") {
            return Err(ErroAgente::novo(
                "MUC3",
                "ERR_ASSERCAO",
                format!("configuração recusada em {sala}: {el}"),
            ));
        }
        Ok(el)
    }

    /// Entra numa sala apresentando a senha dela no
    /// `<x>` de entrada (`<password>`), quando há.
    pub fn entrar_sala_com_senha(
        &mut self,
        sala: &str,
        apelido: &str,
        senha: Option<&str>,
    ) -> Result<String, ErroAgente> {
        let ocupante = format!("{sala}/{apelido}");
        let password = senha
            .map(|s| format!("<password>{}</password>", escapar(s)))
            .unwrap_or_default();
        self.enviar_bruto(
            &format!(
                "<presence to='{ocupante}'><x xmlns='http://jabber.org/protocol/muc'>{password}</x></presence>"
            ),
            "MUC2",
        )?;
        self.esperar_elemento("MUC2", |el| {
            el.contains("<presence")
                && atributo(el, "from").as_deref() == Some(ocupante.as_str())
                && atributo(el, "type").is_none()
                && el.contains("http://jabber.org/protocol/muc#user")
        })
    }

    /// Tenta entrar numa sala e devolve a stanza que
    /// decide a tentativa — a autopresença de sucesso
    /// ou a presença de erro da porta (sala só de
    /// membros, senha, banimento): quem chama lê a
    /// forma e o erro nomeado nela.
    pub fn tentar_entrar_sala(&mut self, sala: &str, apelido: &str) -> Result<String, ErroAgente> {
        let ocupante = format!("{sala}/{apelido}");
        self.enviar_bruto(
            &format!(
                "<presence to='{ocupante}'><x xmlns='http://jabber.org/protocol/muc'/></presence>"
            ),
            "MUC5",
        )?;
        self.esperar_elemento("MUC5", |el| {
            el.contains("<presence")
                && atributo(el, "from").as_deref() == Some(ocupante.as_str())
                && (atributo(el, "type").is_none()
                    || atributo(el, "type").as_deref() == Some("error"))
        })
    }

    /// Fala de grupo (XEP-0045): `groupchat` endereçado
    /// ao JID bare da sala.
    pub fn enviar_grupo(&mut self, sala: &str, corpo: &str) -> Result<(), ErroAgente> {
        let id = self.proximo_id("grupo");
        self.enviar_bruto(
            &format!(
                "<message to='{sala}' type='groupchat' id='{id}'><body>{}</body></message>",
                escapar(corpo)
            ),
            "MUC4",
        )
    }

    /// Espera a reflexão de uma fala de grupo: a
    /// mensagem `groupchat` vinda de `sala/nick` com o
    /// corpo dado — a forma que todos os ocupantes
    /// recebem, remetente incluído.
    pub fn esperar_grupo(
        &mut self,
        sala: &str,
        nick: &str,
        corpo: &str,
    ) -> Result<String, ErroAgente> {
        let de = format!("{sala}/{nick}");
        let alvo = format!("<body>{}</body>", escapar(corpo));
        self.esperar_elemento("MUC4", |el| {
            el.contains("<message")
                && atributo(el, "type").as_deref() == Some("groupchat")
                && atributo(el, "from").as_deref() == Some(de.as_str())
                && el.contains(&alvo)
        })
    }

    /// Espera o histórico ao entrar: cada corpo dado,
    /// na ordem, como fala refletida com o `<delay>`
    /// do instante original (XEP-0203) — é o carimbo
    /// que separa conversa passada de conversa ao vivo.
    pub fn esperar_historico(
        &mut self,
        sala: &str,
        nick: &str,
        corpos: &[&str],
    ) -> Result<Vec<String>, ErroAgente> {
        let mut lidas = Vec::new();
        for corpo in corpos {
            let de = format!("{sala}/{nick}");
            let alvo = format!("<body>{}</body>", escapar(corpo));
            let el = self.esperar_elemento("MUC4", |el| {
                el.contains("<message")
                    && atributo(el, "from").as_deref() == Some(de.as_str())
                    && el.contains(&alvo)
                    && el.contains("<delay")
            })?;
            lidas.push(el);
        }
        Ok(lidas)
    }

    /// Grava a configuração da sala pelo formulário do
    /// dono com os campos dados além do `FORM_TYPE` —
    /// a forma genérica da qual `tornar_persistente` é
    /// o caso de um campo só.
    pub fn configurar_sala(
        &mut self,
        sala: &str,
        campos: &[(&str, &str)],
    ) -> Result<String, ErroAgente> {
        let id = self.proximo_id("cfg");
        let mut form = String::from(
            "<x xmlns='jabber:x:data' type='submit'><field var='FORM_TYPE' type='hidden'><value>http://jabber.org/protocol/muc#roomconfig</value></field>",
        );
        for (var, valor) in campos {
            form.push_str(&format!(
                "<field var='{var}'><value>{}</value></field>",
                escapar(valor)
            ));
        }
        form.push_str("</x>");
        self.enviar_bruto(
            &format!(
                "<iq type='set' id='{id}' to='{sala}'><query xmlns='http://jabber.org/protocol/muc#owner'>{form}</query></iq>"
            ),
            "MUC5",
        )?;
        let el = self.esperar_elemento("MUC5", |el| {
            el.contains("<iq") && atributo(el, "id").as_deref() == Some(id.as_str())
        })?;
        if atributo(&el, "type").as_deref() == Some("error") {
            return Err(ErroAgente::novo(
                "MUC5",
                "ERR_ASSERCAO",
                format!("configuração recusada em {sala}: {el}"),
            ));
        }
        Ok(el)
    }

    /// Um `set` do `muc#admin` com um item cru dentro:
    /// devolve a resposta como veio, pra quem chama
    /// distinguir o resultado do erro nomeado (a
    /// tentativa sem privilégio é medida, não exceção).
    fn administrar(&mut self, sala: &str, item: &str) -> Result<String, ErroAgente> {
        let id = self.proximo_id("admin");
        self.enviar_bruto(
            &format!(
                "<iq type='set' id='{id}' to='{sala}'><query xmlns='http://jabber.org/protocol/muc#admin'>{item}</query></iq>"
            ),
            "MUC5",
        )?;
        self.esperar_elemento("MUC5", |el| {
            el.contains("<iq") && atributo(el, "id").as_deref() == Some(id.as_str())
        })
    }

    /// Concede (ou revoga, com `none`) a afiliação de
    /// um JID pelo `muc#admin`; erro do serviço é erro
    /// do agente.
    pub fn definir_afiliacao(
        &mut self,
        sala: &str,
        jid: &str,
        afiliacao: &str,
    ) -> Result<String, ErroAgente> {
        let el = self.administrar(
            sala,
            &format!("<item jid='{jid}' affiliation='{afiliacao}'/>"),
        )?;
        if atributo(&el, "type").as_deref() == Some("error") {
            return Err(ErroAgente::novo(
                "MUC5",
                "ERR_ASSERCAO",
                format!("afiliação {afiliacao} de {jid} recusada em {sala}: {el}"),
            ));
        }
        Ok(el)
    }

    /// Aplica um papel a um ocupante pelo nick no
    /// `muc#admin` (`none` é o kick) e devolve a
    /// resposta como veio: a recusa `forbidden` de
    /// quem não tem privilégio é fato medido por quem
    /// chama, não erro do instrumento.
    pub fn tentar_definir_papel(
        &mut self,
        sala: &str,
        nick: &str,
        papel: &str,
    ) -> Result<String, ErroAgente> {
        self.administrar(sala, &format!("<item nick='{nick}' role='{papel}'/>"))
    }

    /// O convite mediado (XEP-0045): mensagem à sala
    /// com o `<invite>` nomeando o convidado e o
    /// motivo — a sala é quem entrega.
    pub fn convidar_mediado(
        &mut self,
        sala: &str,
        convidado: &str,
        motivo: &str,
    ) -> Result<(), ErroAgente> {
        self.enviar_bruto(
            &format!(
                "<message to='{sala}'><x xmlns='http://jabber.org/protocol/muc#user'><invite to='{convidado}'><reason>{}</reason></invite></x></message>",
                escapar(motivo)
            ),
            "MUC6",
        )
    }

    /// Espera o convite mediado entregue: a mensagem
    /// vinda da sala com o `<invite>` nomeando quem
    /// convidou no `from` do convite.
    pub fn esperar_convite_mediado(
        &mut self,
        sala: &str,
        convidante: &str,
    ) -> Result<String, ErroAgente> {
        let marca = format!("<invite from='{convidante}'");
        self.esperar_elemento("MUC6", |el| {
            el.contains("<message")
                && atributo(el, "from").as_deref() == Some(sala)
                && el.contains(&marca)
        })
    }

    /// A recusa de um convite: mensagem à sala com o
    /// `<decline>` nomeando quem convidou.
    pub fn recusar_convite(
        &mut self,
        sala: &str,
        convidante: &str,
        motivo: &str,
    ) -> Result<(), ErroAgente> {
        self.enviar_bruto(
            &format!(
                "<message to='{sala}'><x xmlns='http://jabber.org/protocol/muc#user'><decline to='{convidante}'><reason>{}</reason></decline></x></message>",
                escapar(motivo)
            ),
            "MUC6",
        )
    }

    /// Espera a recusa entregue a quem convidou: a
    /// mensagem vinda da sala com o `<decline>`
    /// nomeando quem recusou.
    pub fn esperar_recusa(&mut self, sala: &str, recusante: &str) -> Result<String, ErroAgente> {
        let marca = format!("<decline from='{recusante}'");
        self.esperar_elemento("MUC6", |el| {
            el.contains("<message")
                && atributo(el, "from").as_deref() == Some(sala)
                && el.contains(&marca)
        })
    }

    /// O convite direto: conversa 1:1 com o `<x>` de
    /// `jabber:x:conference` nomeando a sala — gesto
    /// entre contas que o servidor só entrega.
    pub fn convidar_direto(&mut self, para: &str, sala: &str) -> Result<(), ErroAgente> {
        let id = self.proximo_id("direto");
        self.enviar_bruto(
            &format!(
                "<message to='{para}' type='chat' id='{id}'><x xmlns='jabber:x:conference' jid='{sala}'/></message>"
            ),
            "MUC6",
        )
    }

    /// Espera o convite direto como chegou: a mensagem
    /// 1:1 de quem convidou com o `<x>` de conferência
    /// nomeando a sala, intacto.
    pub fn esperar_convite_direto(&mut self, de: &str, sala: &str) -> Result<String, ErroAgente> {
        let de = de.to_string();
        let marca = format!("jid='{sala}'");
        self.esperar_elemento("MUC6", |el| {
            el.contains("<message")
                && atributo(el, "from")
                    .map(|f| do_jid(&f, &de))
                    .unwrap_or(false)
                && el.contains("jabber:x:conference")
                && el.contains(&marca)
        })
    }

    /// A consulta ao arquivo da sala (XEP-0313
    /// endereçado a ela): IQ `set` com o `<query>` do
    /// MAM pro JID da sala, sem filtro — a página
    /// inteira dela. A recusa (quem não é ocupante)
    /// volta como erro do agente com a stanza de erro
    /// na evidência, pra quem chama nomear o fato.
    pub fn consultar_arquivo_sala(&mut self, sala: &str) -> Result<ArquivoMam, ErroAgente> {
        let id = self.proximo_id("mam");
        self.enviar_bruto(
            &format!(
                "<iq type='set' id='{id}' to='{sala}'><query xmlns='urn:xmpp:mam:2' queryid='{id}'/></iq>"
            ),
            "MUC7",
        )?;
        let mut resultados = Vec::new();
        let limite = Instant::now() + self.cfg.timeout;
        loop {
            let el = self.esperar_elemento("MUC7", |el| {
                (el.contains("<message") && el.contains("urn:xmpp:mam:2"))
                    || (el.contains("<iq") && atributo(el, "id").as_deref() == Some(id.as_str()))
            })?;
            if el.contains("<message") {
                resultados.push(el);
                if Instant::now() > limite {
                    return Err(ErroAgente::novo(
                        "MUC7",
                        "ERR_TIMEOUT_PASSO",
                        "o <fin> do MAM da sala não chegou",
                    ));
                }
                continue;
            }
            if atributo(&el, "type").as_deref() == Some("error") {
                return Err(ErroAgente::novo(
                    "MUC7",
                    "ERR_ASSERCAO",
                    format!("arquivo de {sala} recusado: {el}"),
                ));
            }
            let contagem = corpo_tag(&el, "count")
                .and_then(|c| c.parse::<usize>().ok())
                .ok_or_else(|| {
                    ErroAgente::novo(
                        "MUC7",
                        "ERR_ASSERCAO",
                        format!("fin do MAM da sala ilegível: {el}"),
                    )
                })?;
            return Ok(ArquivoMam {
                resultados,
                contagem,
            });
        }
    }

    /// Confirma ao servidor as primeiras `h` stanzas que a
    /// cliente RECEBEU dele (XEP-0198): é a confirmação que
    /// a retomada cobra. Confirmar além do recebido é
    /// violação — servidor real revoga o token e derruba.
    pub fn confirmar_ate(&mut self, h: u64) -> Result<(), ErroAgente> {
        self.enviar_bruto(&format!("<a xmlns='urn:xmpp:sm:3' h='{h}'/>"), "C8")
    }

    /// Fecha o socket sem adeus, preservando o estado de SM
    /// no agente (o `previd` segue acessível).
    pub fn derrubar_sem_adeus(&mut self) {
        self.con = None;
    }

    /// Saída limpa: presença unavailable e fecho do stream.
    pub fn sair(&mut self) -> Result<(), ErroAgente> {
        let _ = self.enviar_bruto("<presence type='unavailable'/>", "C3");
        let _ = self.enviar_bruto("</stream:stream>", "C3");
        self.con = None;
        Ok(())
    }
}

#[cfg(test)]
mod testes_occupant_id {
    use super::{occupant_id_de, occupant_id_opaco};

    const ID: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    #[test]
    fn le_o_id_do_elemento_carimbado() {
        let xml = format!(
            "<presence from='sala@conference.alfa.test/ana'><occupant-id xmlns='urn:xmpp:occupant-id:0' id='{ID}'/></presence>"
        );
        assert_eq!(occupant_id_de(&xml).as_deref(), Some(ID));
    }

    #[test]
    fn sem_elemento_sem_id() {
        assert_eq!(
            occupant_id_de("<presence from='sala@conference.alfa.test/ana'/>"),
            None
        );
    }

    #[test]
    fn opaco_e_64_hex_sem_jid() {
        assert!(occupant_id_opaco(ID));
        assert!(!occupant_id_opaco("ana@alfa.test"));
        assert!(!occupant_id_opaco("abcd"));
        assert!(!occupant_id_opaco(&"z".repeat(64)));
    }
}
