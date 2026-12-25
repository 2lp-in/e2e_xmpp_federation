//! Servidor XMPP falso/roteirizado em processo, pros testes do
//! agente validador (ticket #3): TLS e SCRAM-SHA-256 de verdade
//! no lado servidor, roster/presença/mensagens/offline/MAM/
//! carbons/SM em memória, e sabotagens nomeadas pro aceite.
//! Não é um SUT; é a ponta de bancada do estágio P.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};

use e2e_xmpp_federation::agente::stanza::{ErroLeitura, EventoXml, LeitorXml};

type HmacSha256 = Hmac<Sha256>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sabotagem {
    ScramAssinaturaErrada,
    MamSemFin,
    BindRecusado,
    CarbonsMudo,
    RetomadaPerdida,
}

pub struct Bancada {
    pub porta_starttls: u16,
    pub porta_direta: u16,
    pub ca_der: Vec<u8>,
}

struct ContaReg {
    salt: Vec<u8>,
    iter: u32,
    stored_key: Vec<u8>,
    server_key: Vec<u8>,
}

struct Sessao {
    full: String,
    bare: String,
    tx: Sender<String>,
    carbons: bool,
    sm: Option<String>,
    anunciou: bool,
}

struct FluxoSm {
    dono_full: String,
    fila: Vec<String>,
    /// Quantas stanzas do começo do stream já foram
    /// confirmadas e drenadas: os `h` que o cliente declara
    /// (no <a> e no <resume>) são contagens absolutas, e a
    /// fila guarda só o rabo não-confirmado.
    base: usize,
}

struct Estado {
    dominio: String,
    contas: HashMap<String, ContaReg>,
    roster: HashMap<String, HashMap<String, String>>,
    sessoes: HashMap<String, Sessao>,
    offline: HashMap<String, Vec<String>>,
    arquivo: Vec<(String, String, String)>, // (de_full, para_bare, corpo)
    sm: HashMap<String, FluxoSm>,
    seq_sm: u64,
    sabotagem: Option<Sabotagem>,
}

fn sha256(d: &[u8]) -> Vec<u8> {
    let mut h = Sha256::new();
    h.update(d);
    h.finalize().to_vec()
}

fn hmac(key: &[u8], msg: &[u8]) -> Vec<u8> {
    let mut m = <HmacSha256 as Mac>::new_from_slice(key).expect("hmac");
    m.update(msg);
    m.finalize().into_bytes().to_vec()
}

fn salted(senha: &str, salt: &[u8], iter: u32) -> Vec<u8> {
    let mut out = vec![0u8; 32];
    pbkdf2::pbkdf2::<HmacSha256>(senha.as_bytes(), salt, iter, &mut out).expect("pbkdf2");
    out
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\'', "&apos;")
}

fn attr(xml: &str, nome: &str) -> Option<String> {
    let padrao = format!("{nome}='");
    let i = xml.find(&padrao)? + padrao.len();
    let resto = &xml[i..];
    let f = resto.find('\'')?;
    Some(resto[..f].to_string())
}

/// O texto entre o primeiro '>' e o próximo '<' — o conteúdo
/// de elementos com atributos (auth, response, success).
fn texto_elemento(xml: &str) -> String {
    let Some(i) = xml.find('>') else {
        return String::new();
    };
    let resto = &xml[i + 1..];
    let f = resto.find('<').unwrap_or(resto.len());
    resto[..f].trim().to_string()
}

fn corpo_tag(xml: &str, tag: &str) -> Option<String> {
    let abre = format!("<{tag}>");
    let fecha = format!("</{tag}>");
    let i = xml.find(&abre)? + abre.len();
    let f = xml[i..].find(&fecha)? + i;
    Some(xml[i..f].to_string())
}

mod certs {
    use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};

    pub struct BancadaCerts {
        pub ca_der: Vec<u8>,
        pub config: std::sync::Arc<rustls::ServerConfig>,
    }

    pub fn gerar(dominio: &str) -> BancadaCerts {
        let ca_key = rcgen::KeyPair::generate().expect("chave da CA");
        let mut ca_params =
            rcgen::CertificateParams::new(vec!["ca.e2e.test".to_string()]).expect("params CA");
        ca_params.is_ca = rcgen::IsCa::Ca(rcgen::BasicConstraints::Unconstrained);
        ca_params
            .key_usages
            .push(rcgen::KeyUsagePurpose::KeyCertSign);
        let ca_cert = ca_params.self_signed(&ca_key).expect("CA autoassinada");
        let ca_der = ca_cert.der().to_vec();

        let folha_key = rcgen::KeyPair::generate().expect("chave da folha");
        let mut params =
            rcgen::CertificateParams::new(vec![dominio.to_string()]).expect("params folha");
        params
            .extended_key_usages
            .push(rcgen::ExtendedKeyUsagePurpose::ServerAuth);
        let folha = params
            .signed_by(&folha_key, &ca_cert, &ca_key)
            .expect("folha assinada");
        let config = rustls::ServerConfig::builder_with_provider(std::sync::Arc::new(
            rustls::crypto::aws_lc_rs::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .expect("versões TLS do servidor")
        .with_no_client_auth()
        .with_single_cert(
            vec![
                CertificateDer::from(folha.der().to_vec()),
                CertificateDer::from(ca_der.clone()),
            ],
            PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(folha_key.serialize_der())),
        )
        .expect("config do servidor");
        BancadaCerts {
            ca_der,
            config: std::sync::Arc::new(config),
        }
    }
}

impl Bancada {
    pub fn subir(dominio: &str, contas: &[(&str, &str)], sabotagem: Option<Sabotagem>) -> Bancada {
        // O provedor cripto do rustls precisa estar instalado uma
        // única vez no processo de teste.
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();

        let mut regs = HashMap::new();
        for (usuario, senha) in contas {
            let salt = format!("sal-de-bancada-{usuario}").into_bytes();
            let iter = 4096;
            let sp = salted(senha, &salt, iter);
            let client_key = hmac(&sp, b"Client Key");
            regs.insert(
                format!("{usuario}@{dominio}"),
                ContaReg {
                    salt,
                    iter,
                    stored_key: sha256(&client_key),
                    server_key: hmac(&sp, b"Server Key"),
                },
            );
        }
        let certs = certs::gerar(dominio);
        let estado = Arc::new(Mutex::new(Estado {
            dominio: dominio.to_string(),
            contas: regs,
            roster: HashMap::new(),
            sessoes: HashMap::new(),
            offline: HashMap::new(),
            arquivo: Vec::new(),
            sm: HashMap::new(),
            seq_sm: 0,
            sabotagem,
        }));

        let l1 = TcpListener::bind("127.0.0.1:0").expect("listener starttls");
        let porta_starttls = l1.local_addr().unwrap().port();
        let l2 = TcpListener::bind("127.0.0.1:0").expect("listener direta");
        let porta_direta = l2.local_addr().unwrap().port();

        for (listener, direta) in [(l1, false), (l2, true)] {
            let est = Arc::clone(&estado);
            let cfg = Arc::clone(&certs.config);
            std::thread::spawn(move || {
                for sock in listener.incoming().flatten() {
                    let est2 = Arc::clone(&est);
                    let cfg2 = Arc::clone(&cfg);
                    std::thread::spawn(move || atender(sock, direta, est2, cfg2));
                }
            });
        }
        Bancada {
            porta_starttls,
            porta_direta,
            ca_der: certs.ca_der,
        }
    }
}

/// Um lado da conversa: o laço da sessão lê do socket e da fila
/// de saída (stanzas roteadas por outras sessões), e escreve
/// tudo pela fila — um único escritor por sessão.
struct Lado {
    leitor: LeitorXml<Box<dyn Read + Send>>,
    rx: Receiver<String>,
    saida: Vec<String>,
}

impl Lado {
    fn bombear(&mut self, escritor: &mut dyn Write) {
        for s in self.saida.drain(..) {
            let _ = escritor.write_all(s.as_bytes());
            let _ = escritor.flush();
        }
        while let Ok(s) = self.rx.try_recv() {
            let _ = escritor.write_all(s.as_bytes());
            let _ = escritor.flush();
        }
    }
}

fn enviar(estado: &Arc<Mutex<Estado>>, full: &str, stanza: String) {
    let est = estado.lock().unwrap();
    if let Some(s) = est.sessoes.get(full) {
        let _ = s.tx.send(stanza);
    }
}

fn sessoes_de(estado: &Estado, bare: &str) -> Vec<String> {
    estado
        .sessoes
        .values()
        .filter(|s| s.bare == bare)
        .map(|s| s.full.clone())
        .collect()
}

fn atender(
    sock: TcpStream,
    direta: bool,
    estado: Arc<Mutex<Estado>>,
    config: Arc<rustls::ServerConfig>,
) {
    // Prazo folgado pras fases lock-step e pro handshake (o
    // complete_io do rustls trata timeout curto como erro
    // fatal); o laço de sessão baixa pra 30ms ao dividir.
    let _ = sock.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = sock.set_nodelay(true);
    let dominio = estado.lock().unwrap().dominio.clone();

    // Fase 1: stream em claro (só no modo STARTTLS) e subida TLS.
    let leitor: LeitorXml<Box<dyn Read + Send>>;
    let mut escritor: Box<dyn Write + Send>;
    let sock = sock;
    if direta {
        let conn = match rustls::ServerConnection::new(config) {
            Ok(c) => c,
            Err(_) => return,
        };
        let mut tls = rustls::StreamOwned::new(conn, sock);
        if tls.conn.complete_io(&mut tls.sock).is_err() {
            return;
        }
        let _ = tls.sock.set_read_timeout(Some(Duration::from_millis(30)));
        let (r, w) = dividir_tls(tls);
        leitor = LeitorXml::new(r);
        escritor = w;
    } else {
        let mut ldr = LeitorXml::new(Box::new(sock.try_clone().unwrap()) as Box<dyn Read + Send>);
        match esperar_abertura(&mut ldr) {
            Some(_) => {}
            None => return,
        }
        let mut w = Box::new(sock.try_clone().unwrap()) as Box<dyn Write + Send>;
        let _ = w.write_all(
            format!("<stream:stream from='{dominio}' id='srv1' version='1.0' xmlns='jabber:client' xmlns:stream='http://etherx.jabber.org/streams'>\
                     <stream:features><starttls xmlns='urn:ietf:params:xml:ns:xmpp-tls'><required/></starttls></stream:features>")
                .as_bytes(),
        );
        match proximo_util(&mut ldr) {
            Some(el) if el.contains("<starttls") => {}
            _ => return,
        }
        let _ = w.write_all(b"<proceed xmlns='urn:ietf:params:xml:ns:xmpp-tls'/>");
        let _ = w.flush();
        drop(ldr);
        let conn = match rustls::ServerConnection::new(config) {
            Ok(c) => c,
            Err(_) => return,
        };
        let mut tls = rustls::StreamOwned::new(conn, sock);
        if tls.conn.complete_io(&mut tls.sock).is_err() {
            return;
        }
        let _ = tls.sock.set_read_timeout(Some(Duration::from_millis(30)));
        let (r, w2) = dividir_tls(tls);
        leitor = LeitorXml::new(r);
        escritor = w2;
    }

    let (tx, rx) = channel::<String>();
    let mut lado = Lado {
        leitor,
        rx,
        saida: Vec::new(),
    };

    // Fase 2: abertura pós-TLS, features com SCRAM, autenticação.
    if esperar_abertura(&mut lado.leitor).is_none() {
        return;
    }
    empurra(
        &mut lado,
        &mut escritor,
        format!(
            "<stream:stream from='{dominio}' id='srv2' version='1.0' xmlns='jabber:client' xmlns:stream='http://etherx.jabber.org/streams'>\
                 <stream:features><mechanisms xmlns='urn:ietf:params:xml:ns:xmpp-sasl'><mechanism>SCRAM-SHA-256</mechanism></mechanisms></stream:features>"
        ),
    );
    let auth_el = match proximo_util(&mut lado.leitor) {
        Some(el) => el,
        None => return,
    };
    if !auth_el.contains("<auth") {
        return;
    }
    let inicial = B64.decode(texto_elemento(&auth_el)).unwrap_or_default();
    let inicial = String::from_utf8_lossy(&inicial).to_string();
    // n,,n=<usuario>,r=<nonce-cliente>
    let cliente_first_bare = inicial.trim_start_matches("n,,").to_string();
    let usuario = cliente_first_bare
        .split(',')
        .find_map(|p| p.strip_prefix("n="))
        .unwrap_or("")
        .to_string();
    let nonce_cli = cliente_first_bare
        .split(',')
        .find_map(|p| p.strip_prefix("r="))
        .unwrap_or("")
        .to_string();
    let bare = format!("{usuario}@{dominio}");
    let (salt_b64, iter, nonce_srv) = {
        let est = estado.lock().unwrap();
        match est.contas.get(&bare) {
            Some(c) => (
                B64.encode(&c.salt),
                c.iter,
                format!("{nonce_cli}NONCE-DO-SERVIDOR"),
            ),
            None => return,
        }
    };
    let server_first = format!("r={nonce_srv},s={salt_b64},i={iter}");
    empurra(
        &mut lado,
        &mut escritor,
        format!(
            "<challenge xmlns='urn:ietf:params:xml:ns:xmpp-sasl'>{}</challenge>",
            B64.encode(server_first.as_bytes())
        ),
    );
    let resp_el = match proximo_util(&mut lado.leitor) {
        Some(el) => el,
        None => return,
    };
    let resp = B64.decode(texto_elemento(&resp_el)).unwrap_or_default();
    let resp = String::from_utf8_lossy(&resp).to_string();
    // c=biws,r=<nonce>,p=<prova>
    let prova_b64 = resp
        .split(',')
        .find_map(|p| p.strip_prefix("p="))
        .unwrap_or("");
    let sem_prova = resp
        .rsplit_once(",p=")
        .map(|(a, _)| a.to_string())
        .unwrap_or(resp.clone());
    let auth_message = format!("{cliente_first_bare},{server_first},{sem_prova}");
    let ok = {
        let est = estado.lock().unwrap();
        let conta = est.contas.get(&bare).unwrap();
        let assinatura = hmac(&conta.stored_key, auth_message.as_bytes());
        let prova = B64.decode(prova_b64).unwrap_or_default();
        let client_key: Vec<u8> = prova
            .iter()
            .zip(assinatura.iter())
            .map(|(a, b)| a ^ b)
            .collect();
        sha256(&client_key) == conta.stored_key
    };
    if !ok {
        empurra(
            &mut lado,
            &mut escritor,
            "<failure xmlns='urn:ietf:params:xml:ns:xmpp-sasl'><not-authorized/></failure>"
                .to_string(),
        );
        return;
    }
    let assinatura_srv = {
        let est = estado.lock().unwrap();
        let conta = est.contas.get(&bare).unwrap();
        let mut v = hmac(&conta.server_key, auth_message.as_bytes());
        if est.sabotagem == Some(Sabotagem::ScramAssinaturaErrada) {
            v[0] ^= 0xff;
        }
        B64.encode(v)
    };
    empurra(
        &mut lado,
        &mut escritor,
        format!(
            "<success xmlns='urn:ietf:params:xml:ns:xmpp-sasl'>{}</success>",
            B64.encode(format!("v={assinatura_srv}"))
        ),
    );

    // Fase 3: restart — bind ou resume.
    if esperar_abertura(&mut lado.leitor).is_none() {
        return;
    }
    empurra(
        &mut lado,
        &mut escritor,
        "<stream:stream from='".to_string()
            + &dominio
            + "' id='srv3' version='1.0' xmlns='jabber:client' xmlns:stream='http://etherx.jabber.org/streams'>\
               <stream:features><bind xmlns='urn:ietf:params:xml:ns:xmpp-bind'/><session xmlns='urn:ietf:params:xml:ns:xmpp-session'><optional/></session>\
               <sm xmlns='urn:xmpp:sm:3'/></stream:features>",
    );

    let full: Option<String>;
    let mut sm_id: Option<String> = None;
    // Laço de estabelecimento: pode vir resume ou bind.
    loop {
        let el = match proximo_util(&mut lado.leitor) {
            Some(el) => el,
            None => return,
        };
        if el.contains("<resume") {
            let previd = attr(&el, "previd").unwrap_or_default();
            let h: usize = attr(&el, "h").and_then(|v| v.parse().ok()).unwrap_or(0);
            let sabotado = estado.lock().unwrap().sabotagem == Some(Sabotagem::RetomadaPerdida);
            let fluxo = estado.lock().unwrap().sm.remove(&previd);
            match fluxo {
                Some(f) if !sabotado => {
                    let full_r = f.dono_full.clone();
                    // h absoluto menos o que já foi drenado
                    // por <a>: o que falta reenviar é o rabo
                    // além das confirmadas declaradas agora.
                    let pular = h.saturating_sub(f.base);
                    let reenviar: Vec<String> = f.fila.iter().skip(pular).cloned().collect();
                    {
                        let mut est = estado.lock().unwrap();
                        est.sessoes.insert(
                            full_r.clone(),
                            Sessao {
                                full: full_r.clone(),
                                bare: bare.clone(),
                                tx: tx.clone(),
                                carbons: false,
                                sm: Some(previd.clone()),
                                anunciou: false,
                            },
                        );
                        // O fluxo segue vivo, sem as já confirmadas.
                        est.sm.insert(
                            previd.clone(),
                            FluxoSm {
                                dono_full: full_r.clone(),
                                fila: reenviar.clone(),
                                base: h,
                            },
                        );
                    }
                    empurra(
                        &mut lado,
                        &mut escritor,
                        format!("<resumed xmlns='urn:xmpp:sm:3' previd='{previd}' h='0'/>"),
                    );
                    for stanza in &reenviar {
                        empurra(&mut lado, &mut escritor, stanza.clone());
                    }
                    full = Some(full_r);
                    sm_id = Some(previd);
                    break;
                }
                _ => {
                    empurra(
                        &mut lado,
                        &mut escritor,
                        "<failed xmlns='urn:xmpp:sm:3'><item-not-found/></failed>".to_string(),
                    );
                    return;
                }
            }
        }
        if el.contains("<iq") && el.contains("xmpp-bind") {
            let id = attr(&el, "id").unwrap_or_else(|| "bind1".to_string());
            let recurso = corpo_tag(&el, "resource").unwrap_or_else(|| "celular".to_string());
            if estado.lock().unwrap().sabotagem == Some(Sabotagem::BindRecusado) {
                empurra(
                    &mut lado,
                    &mut escritor,
                    format!(
                        "<iq type='error' id='{id}'><error type='cancel'><conflict xmlns='urn:ietf:params:xml:ns:xmpp-stanzas'/></error></iq>"
                    ),
                );
                return;
            }
            let f = format!("{bare}/{recurso}");
            {
                let mut est = estado.lock().unwrap();
                est.sessoes.insert(
                    f.clone(),
                    Sessao {
                        full: f.clone(),
                        bare: bare.clone(),
                        tx: tx.clone(),
                        carbons: false,
                        sm: None,
                        anunciou: false,
                    },
                );
            }
            empurra(
                &mut lado,
                &mut escritor,
                format!(
                    "<iq type='result' id='{id}'><bind xmlns='urn:ietf:params:xml:ns:xmpp-bind'><jid>{f}</jid></bind></iq>"
                ),
            );
            full = Some(f);
            break;
        }
    }
    let full = full.unwrap();
    let mut entrada_sm: u64 = 0;
    let mut sm_ativo = sm_id.is_some();

    // Fase 4: laço de stanzas.
    loop {
        lado.bombear(&mut escritor);
        let el = match lado.leitor.proximo() {
            Ok(Some(EventoXml::Elemento(el))) => el,
            Ok(Some(EventoXml::FechoStream)) => break,
            Ok(Some(_)) => continue,
            Ok(None) => break, // EOF
            Err(ErroLeitura::Timeout) => continue,
            Err(_) => break,
        };
        if sm_ativo {
            entrada_sm += 1;
        }
        if el.contains("urn:xmpp:sm:3") && el.contains("<r") {
            empurra(
                &mut lado,
                &mut escritor,
                format!("<a xmlns='urn:xmpp:sm:3' h='{entrada_sm}'/>"),
            );
            continue;
        }
        if el.contains("urn:xmpp:sm:3") && el.contains("<a") {
            let h: usize = attr(&el, "h").and_then(|v| v.parse().ok()).unwrap_or(0);
            if let Some(id) = &sm_id {
                let mut est = estado.lock().unwrap();
                if let Some(f) = est.sm.get_mut(id) {
                    // h é absoluto; a fila só tem o rabo.
                    let n = h.saturating_sub(f.base).min(f.fila.len());
                    f.fila.drain(..n);
                    f.base = h;
                }
            }
            continue;
        }
        if el.contains("<enable") && el.contains("urn:xmpp:sm:3") {
            let id = {
                let mut est = estado.lock().unwrap();
                est.seq_sm += 1;
                let id = format!(
                    "sm-{}-{}",
                    est.seq_sm,
                    full.rsplit('/').next().unwrap_or("r")
                );
                est.sm.insert(
                    id.clone(),
                    FluxoSm {
                        dono_full: full.clone(),
                        fila: Vec::new(),
                        base: 0,
                    },
                );
                if let Some(s) = est.sessoes.get_mut(&full) {
                    s.sm = Some(id.clone());
                }
                id
            };
            sm_id = Some(id.clone());
            sm_ativo = true;
            entrada_sm = 0;
            empurra(
                &mut lado,
                &mut escritor,
                format!("<enabled xmlns='urn:xmpp:sm:3' id='{id}' resume='true'/>"),
            );
            continue;
        }
        tratar_stanza(&el, &full, &bare, &estado, &mut lado, &mut escritor);
    }

    // Desconexão: some do mapa de sessões; presença unavailable
    // pra quem assinava, se tinha anunciado.
    let anunciou = {
        let mut est = estado.lock().unwrap();
        let a = est.sessoes.get(&full).map(|s| s.anunciou).unwrap_or(false);
        est.sessoes.remove(&full);
        a
    };
    if anunciou {
        difundir_presenca(&estado, &bare, &full, Some("unavailable"));
    }
}

fn empurra(lado: &mut Lado, escritor: &mut dyn Write, s: String) {
    lado.saida.push(s);
    lado.bombear(escritor);
}

fn proximo_util(leitor: &mut LeitorXml<Box<dyn Read + Send>>) -> Option<String> {
    let limite = std::time::Instant::now() + Duration::from_secs(10);
    loop {
        match leitor.proximo() {
            Ok(Some(EventoXml::Elemento(el))) => return Some(el),
            Ok(Some(_)) => return None,
            Ok(None) => return None,
            Err(ErroLeitura::Timeout) => {
                if std::time::Instant::now() > limite {
                    return None;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(_) => return None,
        }
    }
}

fn esperar_abertura(leitor: &mut LeitorXml<Box<dyn Read + Send>>) -> Option<String> {
    let limite = std::time::Instant::now() + Duration::from_secs(10);
    loop {
        match leitor.proximo() {
            Ok(Some(EventoXml::Abertura(a))) => return Some(a),
            Ok(_) => return None,
            Err(ErroLeitura::Timeout) => {
                if std::time::Instant::now() > limite {
                    return None;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(_) => return None,
        }
    }
}

fn dividir_tls(
    tls: rustls::StreamOwned<rustls::ServerConnection, TcpStream>,
) -> (Box<dyn Read + Send>, Box<dyn Write + Send>) {
    // Leitura e escrita precisam de donos separados: o stream
    // TLS vai pra um Mutex compartilhado, com um leitor que
    // trava por chamada e um escritor idem. O protocolo é
    // lock-step por sessão, então a contenção é curta.
    use std::sync::{Arc, Mutex};
    struct L(Arc<Mutex<rustls::StreamOwned<rustls::ServerConnection, TcpStream>>>);
    impl Read for L {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().read(buf)
        }
    }
    struct E(Arc<Mutex<rustls::StreamOwned<rustls::ServerConnection, TcpStream>>>);
    impl Write for E {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().write(buf)
        }
        fn flush(&mut self) -> std::io::Result<()> {
            self.0.lock().unwrap().flush()
        }
    }
    let compartilhado = Arc::new(Mutex::new(tls));
    (
        Box::new(L(Arc::clone(&compartilhado))),
        Box::new(E(compartilhado)),
    )
}

fn sub_roster(estado: &Estado, de: &str, sobre: &str) -> String {
    estado
        .roster
        .get(de)
        .and_then(|m| m.get(sobre))
        .cloned()
        .unwrap_or_else(|| "none".to_string())
}

fn difundir_presenca(estado: &Arc<Mutex<Estado>>, bare: &str, full: &str, tipo: Option<&str>) {
    let alvos: Vec<String> = {
        let est = estado.lock().unwrap();
        let mut v = Vec::new();
        for (outro, mapa) in est.roster.iter() {
            let sub = mapa.get(bare).cloned().unwrap_or_default();
            if outro != bare && (sub == "from" || sub == "both") {
                v.extend(sessoes_de(&est, outro));
            }
        }
        v
    };
    let stanza = match tipo {
        Some(t) => format!("<presence from='{full}' type='{t}'/>"),
        None => format!("<presence from='{full}'/>"),
    };
    for alvo in alvos {
        enviar(estado, &alvo, stanza.clone());
    }
}

fn tratar_stanza(
    el: &str,
    full: &str,
    bare: &str,
    estado: &Arc<Mutex<Estado>>,
    lado: &mut Lado,
    escritor: &mut dyn Write,
) {
    // IQ: roster, carbons, MAM, disco mínimo.
    if el.contains("<iq") {
        let id = attr(el, "id").unwrap_or_else(|| "iq1".to_string());
        let tipo = attr(el, "type").unwrap_or_default();
        if el.contains("jabber:iq:roster") && tipo == "get" {
            let itens: String = {
                let est = estado.lock().unwrap();
                est.roster
                    .get(bare)
                    .map(|m| {
                        m.iter()
                            .map(|(j, s)| format!("<item jid='{j}' subscription='{s}'/>"))
                            .collect()
                    })
                    .unwrap_or_default()
            };
            empurra(
                lado,
                escritor,
                format!(
                    "<iq type='result' id='{id}'><query xmlns='jabber:iq:roster'>{itens}</query></iq>"
                ),
            );
            return;
        }
        if el.contains("jabber:iq:roster") && tipo == "set" {
            if let Some(jid) = attr(el, "jid") {
                let alvo_bare = jid.split('/').next().unwrap_or(&jid).to_string();
                {
                    let mut est = estado.lock().unwrap();
                    est.roster
                        .entry(bare.to_string())
                        .or_default()
                        .entry(alvo_bare.clone())
                        .or_insert_with(|| "none".to_string());
                }
                empurra(lado, escritor, format!("<iq type='result' id='{id}'/>"));
                // Push pra todas as sessões do dono.
                let (push, donos) = {
                    let est = estado.lock().unwrap();
                    (
                        format!(
                            "<iq type='set' id='push-{id}'><query xmlns='jabber:iq:roster'><item jid='{alvo_bare}' subscription='{}'/></query></iq>",
                            sub_roster(&est, bare, &alvo_bare)
                        ),
                        sessoes_de(&est, bare),
                    )
                };
                for s in donos {
                    enviar(estado, &s, push.clone());
                }
            }
            return;
        }
        if el.contains("urn:xmpp:carbons:2") && el.contains("<enable") {
            {
                let mut est = estado.lock().unwrap();
                if let Some(s) = est.sessoes.get_mut(full) {
                    s.carbons = true;
                }
            }
            empurra(lado, escritor, format!("<iq type='result' id='{id}'/>"));
            return;
        }
        if el.contains("urn:xmpp:mam:2") {
            // O campo `with` do formulário — não o primeiro
            // <value> qualquer (o FORM_TYPE vem antes).
            let com = el
                .split("var='with'")
                .nth(1)
                .and_then(|resto| corpo_tag(resto, "value"))
                .or_else(|| attr(el, "with"))
                .unwrap_or_default();
            let resultados: Vec<(String, String, String)> = {
                let est = estado.lock().unwrap();
                est.arquivo
                    .iter()
                    .filter(|(de, para, _)| {
                        let de_bare = de.split('/').next().unwrap_or(de);
                        (de_bare == bare && para == &com) || (de_bare == com && para == bare)
                    })
                    .cloned()
                    .collect()
            };
            let queryid = attr(el, "queryid").unwrap_or_else(|| "q1".to_string());
            for (i, (de, para, corpo)) in resultados.iter().enumerate() {
                let para_full = format!("{para}/celular");
                let _ = para_full;
                let stanza = format!(
                    "<message from='{bare}' to='{full}'><result xmlns='urn:xmpp:mam:2' queryid='{queryid}' id='m{i}'><forwarded xmlns='urn:xmpp:forward:0'><delay xmlns='urn:xmpp:delay' stamp='2026-12-24T00:00:00Z'/><message from='{de}' to='{para}' type='chat'><body>{}</body></message></forwarded></result></message>",
                    esc(corpo)
                );
                empurra(lado, escritor, stanza);
            }
            let sabotado = estado.lock().unwrap().sabotagem == Some(Sabotagem::MamSemFin);
            if !sabotado {
                empurra(
                    lado,
                    escritor,
                    format!(
                        "<iq type='result' id='{id}'><fin xmlns='urn:xmpp:mam:2'><set xmlns='http://jabber.org/protocol/rsm'><count>{}</count></set></fin></iq>",
                        resultados.len()
                    ),
                );
            }
            return;
        }
        // IQ desconhecido: erro nomeado, nunca silêncio.
        empurra(
            lado,
            escritor,
            format!(
                "<iq type='error' id='{id}'><error type='cancel'><feature-not-implemented xmlns='urn:ietf:params:xml:ns:xmpp-stanzas'/></error></iq>"
            ),
        );
        return;
    }

    // Presença.
    if el.contains("<presence") {
        let tipo = attr(el, "type");
        match tipo.as_deref() {
            Some("subscribe") => {
                if let Some(para) = attr(el, "to") {
                    let alvo = para.split('/').next().unwrap_or(&para).to_string();
                    let alvos = sessoes_de(&estado.lock().unwrap(), &alvo);
                    for s in alvos {
                        enviar(
                            estado,
                            &s,
                            format!("<presence from='{full}' to='{s}' type='subscribe'/>"),
                        );
                    }
                }
            }
            Some("subscribed") => {
                if let Some(para) = attr(el, "to") {
                    let alvo = para.split('/').next().unwrap_or(&para).to_string();
                    {
                        let mut est = estado.lock().unwrap();
                        // Quem aprovou (bare) entra no roster do alvo como "from";
                        // o alvo ganha "to" sobre quem aprovou; se já havia o
                        // caminho inverso, os dois lados viram "both".
                        let do_alvo = est
                            .roster
                            .entry(alvo.clone())
                            .or_default()
                            .entry(bare.to_string())
                            .or_insert_with(|| "none".to_string())
                            .clone();
                        let novo_alvo = if do_alvo == "from" || do_alvo == "both" {
                            "both"
                        } else {
                            "to"
                        };
                        est.roster
                            .get_mut(&alvo)
                            .unwrap()
                            .insert(bare.to_string(), novo_alvo.to_string());
                        let do_aprovador = est
                            .roster
                            .entry(bare.to_string())
                            .or_default()
                            .entry(alvo.clone())
                            .or_insert_with(|| "none".to_string())
                            .clone();
                        let novo_aprov = if do_aprovador == "to" || do_aprovador == "both" {
                            "both"
                        } else {
                            "from"
                        };
                        est.roster
                            .get_mut(bare)
                            .unwrap()
                            .insert(alvo.clone(), novo_aprov.to_string());
                    }
                    let alvos = sessoes_de(&estado.lock().unwrap(), &alvo);
                    for s in alvos {
                        enviar(
                            estado,
                            &s,
                            format!("<presence from='{full}' to='{s}' type='subscribed'/>"),
                        );
                    }
                }
            }
            Some("unavailable") => {
                {
                    let mut est = estado.lock().unwrap();
                    if let Some(s) = est.sessoes.get_mut(full) {
                        s.anunciou = false;
                    }
                }
                difundir_presenca(estado, bare, full, Some("unavailable"));
            }
            _ => {
                // Presença inicial: anuncia e drena a fila offline.
                {
                    let mut est = estado.lock().unwrap();
                    if let Some(s) = est.sessoes.get_mut(full) {
                        s.anunciou = true;
                    }
                }
                difundir_presenca(estado, bare, full, None);
                // Presença dos contatos online pra quem acabou de chegar.
                let contatos: Vec<String> = {
                    let est = estado.lock().unwrap();
                    let mut v = Vec::new();
                    if let Some(mapa) = est.roster.get(bare) {
                        for (contato, sub) in mapa {
                            if sub == "to" || sub == "both" {
                                for s in sessoes_de(&est, contato) {
                                    if est.sessoes.get(&s).map(|x| x.anunciou).unwrap_or(false) {
                                        v.push(format!("<presence from='{s}'/>"));
                                    }
                                }
                            }
                        }
                    }
                    v
                };
                for c in contatos {
                    empurra(lado, escritor, c);
                }
                let fila: Vec<String> = {
                    let mut est = estado.lock().unwrap();
                    est.offline.remove(bare).unwrap_or_default()
                };
                for stanza in fila {
                    entregar(estado, full, stanza, lado, escritor);
                }
            }
        }
        return;
    }

    // Mensagem de chat: arquiva, roteia, espelha carbons.
    if el.contains("<message") {
        let para = attr(el, "to").unwrap_or_default();
        let para_bare = para.split('/').next().unwrap_or(&para).to_string();
        let corpo = corpo_tag(el, "body").unwrap_or_default();
        let stanza = format!(
            "<message from='{full}' to='{para}' type='chat'><body>{}</body></message>",
            esc(&corpo)
        );
        {
            let mut est = estado.lock().unwrap();
            est.arquivo
                .push((full.to_string(), para_bare.clone(), corpo.clone()));
        }
        let sabotado = estado.lock().unwrap().sabotagem == Some(Sabotagem::CarbonsMudo);
        // Cópia <sent> pros outros recursos do remetente.
        if !sabotado {
            let outros: Vec<String> = {
                let est = estado.lock().unwrap();
                est.sessoes
                    .values()
                    .filter(|s| s.bare == bare && s.full != full && s.carbons)
                    .map(|s| s.full.clone())
                    .collect()
            };
            for alvo in outros {
                let copia = format!(
                    "<message from='{bare}' to='{alvo}'><sent xmlns='urn:xmpp:carbons:2'><forwarded xmlns='urn:xmpp:forward:0'>{stanza}</forwarded></sent></message>"
                );
                enviar(estado, &alvo, copia);
            }
        }
        let destinos = sessoes_de(&estado.lock().unwrap(), &para_bare);
        if destinos.is_empty() {
            let mut est = estado.lock().unwrap();
            est.offline
                .entry(para_bare.clone())
                .or_default()
                .push(stanza);
        } else {
            for alvo in &destinos {
                entregar(estado, alvo, stanza.clone(), lado, escritor);
            }
            // Cópia <received> pros outros recursos do destinatário.
            if !sabotado {
                let est = estado.lock().unwrap();
                let com_carbons: Vec<String> = est
                    .sessoes
                    .values()
                    .filter(|s| s.bare == para_bare && s.carbons)
                    .map(|s| s.full.clone())
                    .collect();
                drop(est);
                for alvo in com_carbons {
                    let copia = format!(
                        "<message from='{para_bare}' to='{alvo}'><received xmlns='urn:xmpp:carbons:2'><forwarded xmlns='urn:xmpp:forward:0'>{stanza}</forwarded></received></message>"
                    );
                    enviar(estado, &alvo, copia);
                }
            }
        }
    }
}

/// Entrega uma stanza a uma sessão pela fila dela (o laço da
/// sessão bombeia e escreve). Com SM ativo no destino, a
/// stanza entra também na fila de não-confirmadas do fluxo,
/// pra retomada reenviar o que não foi confirmado.
fn entregar(
    estado: &Arc<Mutex<Estado>>,
    alvo_full: &str,
    stanza: String,
    _lado: &mut Lado,
    _escritor: &mut dyn Write,
) {
    let sm_id = {
        let est = estado.lock().unwrap();
        est.sessoes.get(alvo_full).and_then(|s| s.sm.clone())
    };
    if let Some(id) = sm_id {
        let mut est = estado.lock().unwrap();
        if let Some(f) = est.sm.get_mut(&id) {
            f.fila.push(stanza.clone());
        }
    }
    enviar(estado, alvo_full, stanza);
}
