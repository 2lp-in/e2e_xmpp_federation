//! A ponta nativa do Cochicho: a casca mínima que a
//! bancada do e2e_xmpp_federation (ticket #12) dá ao
//! `cochicho-core` fora do navegador.
//!
//! O núcleo foi desenhado pra plataforma prover o
//! WebSocket (`canal.rs` dele: fora do navegador, "um
//! cliente nativo que mora fora do núcleo"). Esta ponta
//! é esse cliente nativo: implementa `FabricaCanal` e
//! `CanalMensagens` sobre TCP + rustls (confiando na
//! CA que a bancada passar) + tungstenite, com o
//! subprotocolo `xmpp` da RFC 7395, e dirige os futuros
//! do transporte com um executor mínimo — o canal
//! bloqueia por dentro, então nenhum futuro fica
//! pendente de verdade.
//!
//! O protocolo com o runner é de linhas em
//! stdin/stdout, um comando por linha, cargas XML em
//! base64 (stanza pode conter qualquer byte válido):
//!
//!   CONECTAR <jid> <senha-b64> <endpoint> <recurso|-> <ca-der>
//!   RETOMAR <jid> <senha-b64> <endpoint> <ca-der> <previd> <h> <jid-completo>
//!       → OK <jid-completo> | ERRO <texto>
//!   ENVIAR <xml-b64> → OK | ERRO <texto>
//!   PROXIMO <ms> → STANZA <xml-b64> | NONZA r |
//!       NONZA a <h> | NONZA enabled <id|-> <true|false> |
//!       NONZA resumed <h> | NONZA failed | CAIU <texto> |
//!       ESGOTADO
//!   FECHAR → OK      (o <close/> da RFC 7395 e o canal)
//!   DERRUBAR → OK    (derruba o transporte sem adeus)
//!   SAIR             (encerra a ponta)
//!
//! E os comandos do device OMEMO (ticket #57), que
//! dirigem o `DispositivoOmemo` do núcleo sobre um
//! `StoreMemoria`, na mesma thread da sessão:
//!
//!   OMEMO_INICIAR → OK <device_id>
//!   OMEMO_PUBLICAR → OK <modo-devicelist> <modo-bundle>
//!       (publica devicelist e bundle via `omemo::pep`;
//!       o modo é `com-opcoes` ou
//!       `sem-opcoes-apos-conflict`/`sem-opcoes-apos-precondition-not-met`)
//!   OMEMO_LER <jid> → OK <ids-csv|-> <sem-sessao-csv|->
//!       (lê devicelist e bundles do contato pelo PEP
//!       e registra no device, abrindo as sessões)
//!   OMEMO_CIFRAR <jid> <id-msg> <texto-b64>
//!       → OK <stanza-b64> <contato-csv|-> (a stanza
//!       NÃO vai ao fio: quem envia é o runner)
//!   OMEMO_DECIFRAR <jid> <xml-b64> → OK <texto-b64>
//!
//! Cada sessão vive numa thread dona do transporte: é
//! ela que executa os comandos em ordem. Um PROXIMO que
//! estoura o prazo responde ESGOTADO e **suja** a
//! sessão: dali em diante a ponta recusa comandos
//! (menos SAIR), porque a resposta atrasada do fio não
//! pode ser confundida com a do comando seguinte. A
//! sessão suja é descartada pelo runner, que desmonta
//! o processo.

use std::future::Future;
use std::io::{BufRead, BufReader, Cursor, Write};
use std::net::TcpStream;
use std::pin::pin;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::task::{Context, Poll, Wake};
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as Base64;
use cochicho_core::omemo::pep::{self, ErroPublicacao};
use cochicho_core::{
    CanalMensagens, ConfigConexao, DispositivoOmemo, ErroTransporte, EventoFio, FabricaCanal,
    NonzaSm, RetomadaSm, StoreMemoria, TransporteWebSocket, TransporteXmpp,
};
use jid::{BareJid, FullJid};
use minidom::Element;
use std::str::FromStr;

// ————————————————— Executor mínimo —————————————————

struct Acordador;

impl Wake for Acordador {
    fn wake(self: Arc<Self>) {}
}

/// Dirige um futuro até o fim. Os futuros do transporte
/// só aguardam o canal, e o canal desta ponta resolve
/// tudo na hora (bloqueando a thread): `Pending` aqui
/// só pode ser espasmo de escalonamento, nunca espera
/// real.
fn bloquear<F: Future>(fut: F) -> F::Output {
    let waker = Arc::new(Acordador).into();
    let mut cx = Context::from_waker(&waker);
    let mut fut = pin!(fut);
    loop {
        match fut.as_mut().poll(&mut cx) {
            Poll::Ready(v) => return v,
            Poll::Pending => std::thread::yield_now(),
        }
    }
}

// ————————————————— O canal nativo —————————————————

type FluxoTls = rustls::StreamOwned<rustls::ClientConnection, TcpStream>;
type SoqueteWs = tungstenite::WebSocket<FluxoTls>;

struct CanalNativo {
    ws: SoqueteWs,
}

impl CanalMensagens for CanalNativo {
    async fn enviar(&mut self, texto: String) -> Result<(), ErroTransporte> {
        self.ws
            .send(tungstenite::Message::Text(texto.into()))
            .map_err(|_| ErroTransporte::CanalFechado)
    }

    async fn receber(&mut self) -> Option<String> {
        loop {
            match self.ws.read() {
                Ok(tungstenite::Message::Text(t)) => return Some(t.to_string()),
                Ok(tungstenite::Message::Ping(p)) => {
                    let _ = self.ws.send(tungstenite::Message::Pong(p));
                }
                Ok(tungstenite::Message::Close(_)) => return None,
                Ok(_) => {}
                Err(tungstenite::Error::Io(e))
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) =>
                {
                    // Fatia de leitura estourou: o
                    // soquete segue vivo, tenta de novo.
                }
                Err(_) => return None,
            }
        }
    }

    async fn fechar(&mut self) {
        let _ = self.ws.close(None);
    }
}

#[derive(Clone)]
struct FabricaNativa {
    raiz: Arc<rustls::RootCertStore>,
}

impl FabricaNativa {
    fn do_ca_der(der: &[u8]) -> Result<FabricaNativa, ErroTransporte> {
        let mut raiz = rustls::RootCertStore::empty();
        raiz.add(rustls::pki_types::CertificateDer::from(der.to_vec()))
            .map_err(|e| ErroTransporte::Tls(format!("CA da bancada recusada: {e}")))?;
        Ok(FabricaNativa {
            raiz: Arc::new(raiz),
        })
    }
}

impl FabricaCanal for FabricaNativa {
    type Canal = CanalNativo;

    async fn abrir(&mut self, endpoint: &str) -> Result<CanalNativo, ErroTransporte> {
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        let sem_esquema = endpoint.strip_prefix("wss://").ok_or_else(|| {
            ErroTransporte::Configuracao(format!("endpoint sem wss://: {endpoint}"))
        })?;
        let (autoridade, caminho) = match sem_esquema.find('/') {
            Some(i) => (&sem_esquema[..i], &sem_esquema[i..]),
            None => (sem_esquema, "/"),
        };
        let (host, porta) = autoridade
            .rsplit_once(':')
            .ok_or_else(|| ErroTransporte::Configuracao(format!("endpoint sem porta: {endpoint}")))?;
        let porta: u16 = porta
            .parse()
            .map_err(|_| ErroTransporte::Configuracao(format!("porta inválida: {autoridade}")))?;
        // A rede da bancada é loopback selado: domínio
        // sob `.test` resolve pro 127.0.0.1 da instância,
        // como em todo o instrumento. O nome conferido
        // no TLS é o do endpoint, não o do soquete.
        let destino = if host.ends_with(".test") {
            ("127.0.0.1", porta)
        } else {
            (host, porta)
        };
        let tcp = TcpStream::connect(destino)
            .map_err(|e| ErroTransporte::Dns(format!("conectar {host}:{porta}: {e}")))?;
        tcp.set_read_timeout(Some(Duration::from_millis(400)))
            .map_err(|e| ErroTransporte::Dns(format!("timeout de leitura: {e}")))?;
        let _ = tcp.set_nodelay(true);

        let config = rustls::ClientConfig::builder_with_provider(Arc::new(
            rustls::crypto::aws_lc_rs::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .map_err(|e| ErroTransporte::Tls(format!("versões de protocolo: {e}")))?
        .with_root_certificates((*self.raiz).clone())
        .with_no_client_auth();
        let nome = rustls::pki_types::ServerName::try_from(host.to_string())
            .map_err(|e| ErroTransporte::Tls(format!("nome do servidor inválido: {e}")))?;
        let conexao = rustls::ClientConnection::new(Arc::new(config), nome)
            .map_err(|e| ErroTransporte::Tls(format!("sessão TLS: {e}")))?;
        let fluxo = rustls::StreamOwned::new(conexao, tcp);

        let uri: tungstenite::http::Uri = format!("wss://{host}:{porta}{caminho}")
            .parse()
            .map_err(|e| ErroTransporte::Configuracao(format!("uri inválida: {e}")))?;
        let pedido = tungstenite::client::ClientRequestBuilder::new(uri)
            .with_sub_protocol("xmpp");
        let (ws, _resposta) = tungstenite::client::client_with_config(pedido, fluxo, None)
            .map_err(|e| ErroTransporte::WebSocketRecusado(format!("handshake: {e}")))?;
        Ok(CanalNativo { ws })
    }
}

// ————————————————— A sessão (thread dona) —————————————————

enum Comando {
    Conectar(FabricaNativa, ConfigConexao),
    Enviar(Element),
    Proximo,
    Fechar,
    Derrubar,
    OmemoIniciar,
    OmemoPublicar,
    OmemoLer(BareJid),
    OmemoCifrar(BareJid, String, String),
    OmemoDecifrar(BareJid, Element),
}

fn serializar(el: &Element) -> String {
    let mut bytes = Vec::new();
    let _ = el.write_to(&mut bytes);
    Base64.encode(&bytes)
}

fn formatar_evento(evento: EventoFio) -> String {
    match evento {
        EventoFio::Stanza(el) => format!("STANZA {}", serializar(&el)),
        EventoFio::NonzaSm(NonzaSm::PedidoAck) => "NONZA r".to_string(),
        EventoFio::NonzaSm(NonzaSm::Ack { h }) => format!("NONZA a {h}"),
        EventoFio::NonzaSm(NonzaSm::Ativado { id, retomavel }) => {
            format!("NONZA enabled {} {retomavel}", id.as_deref().unwrap_or("-"))
        }
        EventoFio::NonzaSm(NonzaSm::Retomado { h }) => format!("NONZA resumed {h}"),
        EventoFio::NonzaSm(NonzaSm::Falhou) => "NONZA failed".to_string(),
        EventoFio::Caiu(e) => format!("CAIU {e}"),
    }
}

// ————————————————— O device OMEMO na sessão —————————————————

/// Embrulha um `<pubsub>` do `omemo::pep` num `<iq>`
/// pela serialização (o mesmo expediente da fronteira
/// do núcleo): a ponta compõe stanza como texto em
/// todo o harness, e o parse valida a forma.
fn montar_iq(tipo: &str, id: &str, para: Option<&BareJid>, pubsub: &Element) -> Result<Element, String> {
    let destino = para.map(|j| format!(" to='{j}'")).unwrap_or_default();
    let xml = format!(
        "<iq xmlns='jabber:client' type='{tipo}' id='{id}'{destino}>{pubsub}</iq>",
        pubsub = String::from(pubsub)
    );
    Element::from_reader(&mut Cursor::new(xml.as_bytes())).map_err(|e| format!("montando o iq {id}: {e}"))
}

/// Envia um iq e espera a resposta com o mesmo id,
/// descartando o resto do fio (notificações PEP e
/// presenças que cruzem a espera não são o alvo de
/// nenhum comando OMEMO; quem observa o fio de
/// verdade é o runner, pelo PROXIMO fora destes
/// comandos). Sem resposta, o transporte segura a
/// espera — o servidor da bancada responde iq sempre.
fn iq_esperar(
    t: &mut TransporteWebSocket<FabricaNativa>,
    iq: Element,
    id: &str,
) -> Result<Element, String> {
    bloquear(t.enviar(iq)).map_err(|e| format!("enviando o iq {id}: {e}"))?;
    loop {
        match bloquear(t.proximo()) {
            EventoFio::Stanza(el) => {
                if el.name() == "iq" && el.attr("id") == Some(id) {
                    return Ok(el);
                }
            }
            EventoFio::Caiu(e) => return Err(format!("o fio caiu esperando o iq {id}: {e}")),
            _ => {}
        }
    }
}

/// Um publish PEP com a régua do núcleo: erro
/// classificado como `conflict` ou
/// `precondition-not-met` republica **sem**
/// publish-options; resultado direto e republicação
/// aceita devolvem o modo, pra evidência nomear o
/// caminho que o fio tomou.
fn publicar_pep(
    t: &mut TransporteWebSocket<FabricaNativa>,
    id: &str,
    destino: &BareJid,
    com_opcoes: Element,
    sem_opcoes: Element,
) -> Result<String, String> {
    // PEP é o pubsub da própria conta: o iq vai
    // endereçado ao JID bare dela — sem destino, o
    // iq cai no servidor, que não tem pubsub e
    // recusa com service-unavailable (medido no #57).
    let resposta = iq_esperar(t, montar_iq("set", id, Some(destino), &com_opcoes)?, id)?;
    match resposta.attr("type") {
        Some("result") => Ok("com-opcoes".to_string()),
        Some("error") => {
            let condicao = match pep::erro_de_publicacao(&resposta) {
                Some(ErroPublicacao::ConflitoDeOpcoes) => "conflict",
                Some(ErroPublicacao::PrecondicaoFaltante) => "precondition-not-met",
                Some(ErroPublicacao::RecusaDoServidor(c)) => {
                    return Err(format!("publish recusado pelo servidor: {c}"));
                }
                None => return Err("publish recusado com erro não classificável".to_string()),
            };
            let resposta2 = iq_esperar(t, montar_iq("set", id, Some(destino), &sem_opcoes)?, id)?;
            match resposta2.attr("type") {
                Some("result") => Ok(format!("sem-opcoes-apos-{condicao}")),
                outro => Err(format!(
                    "republicação sem opções recusada (type={outro:?})"
                )),
            }
        }
        outro => Err(format!("resposta de publish inesperada (type={outro:?})")),
    }
}

/// Lê um nó PEP de um contato (ou o próprio, sem
/// destino) e devolve o payload do item presente,
/// qualquer que seja o id dele.
fn ler_no_pep(
    t: &mut TransporteWebSocket<FabricaNativa>,
    id: &str,
    para: Option<&BareJid>,
    no: &str,
) -> Result<Element, String> {
    let pedido = pep::pedir_items(no);
    let resposta = iq_esperar(t, montar_iq("get", id, para, &pedido)?, id)?;
    if resposta.attr("type") == Some("error") {
        return Err(format!("leitura do nó {no} recusada pelo servidor"));
    }
    pep::extrair_payload(&resposta, no)
        .ok_or_else(|| format!("o nó {no} veio sem item na resposta"))
}

fn csv(ids: &[u32]) -> String {
    if ids.is_empty() {
        "-".to_string()
    } else {
        ids.iter().map(u32::to_string).collect::<Vec<_>>().join(",")
    }
}

fn sessao(rx: Receiver<Comando>, tx: Sender<String>) {
    let mut transporte: Option<TransporteWebSocket<FabricaNativa>> = None;
    let mut nosso_jid: Option<BareJid> = None;
    let mut device: Option<DispositivoOmemo> = None;
    let mut contador_iq: u32 = 0;
    while let Ok(cmd) = rx.recv() {
        let resposta = match cmd {
            Comando::Conectar(fabrica, cfg) => {
                nosso_jid = Some(cfg.jid.clone());
                let mut t = TransporteWebSocket::new(fabrica);
                match bloquear(t.conectar(&cfg)) {
                    Ok(jid) => {
                        transporte = Some(t);
                        format!("OK {jid}")
                    }
                    Err(e) => format!("ERRO {e}"),
                }
            }
            Comando::OmemoIniciar => match (&nosso_jid, &device) {
                (_, Some(d)) => format!("OK {}", d.device_id()),
                (Some(jid), None) => {
                    match DispositivoOmemo::abrir(jid.clone(), None, Box::new(StoreMemoria::novo())) {
                        Ok(d) => {
                            let id = d.device_id();
                            device = Some(d);
                            format!("OK {id}")
                        }
                        Err(e) => format!("ERRO abrir o device: {e}"),
                    }
                }
                (None, None) => "ERRO sem sessão (CONECTAR primeiro)".to_string(),
            },
            Comando::OmemoPublicar => {
                let (Some(t), Some(d)) = (transporte.as_mut(), device.as_mut()) else {
                    let _ = tx.send(
                        "ERRO sem sessão ou sem device (CONECTAR e OMEMO_INICIAR primeiro)"
                            .to_string(),
                    );
                    continue;
                };
                let id_device = d.device_id();
                contador_iq += 1;
                let id_dl = format!("omemo-devicelist-{contador_iq}");
                let pub_dl = publicar_pep(
                    t,
                    &id_dl,
                    &d.nosso_jid().clone(),
                    pep::publicar_devicelist(&[id_device]),
                    pep::publicar_devicelist_sem_opcoes(&[id_device]),
                );
                let resultado = pub_dl.and_then(|modo_dl| {
                    let bundle = d
                        .bundle_proprio()
                        .map_err(|e| format!("bundle próprio: {e}"))?;
                    contador_iq += 1;
                    let id_b = format!("omemo-bundle-{contador_iq}");
                    let sem = pep::publicar_bundle_sem_opcoes(id_device, &bundle);
                    let com = pep::publicar_bundle(id_device, &bundle);
                    publicar_pep(t, &id_b, &d.nosso_jid().clone(), com, sem)
                        .map(|modo_b| format!("OK {modo_dl} {modo_b}"))
                });
                resultado.unwrap_or_else(|e| format!("ERRO {e}"))
            }
            Comando::OmemoLer(contato) => {
                let (Some(t), Some(d)) = (transporte.as_mut(), device.as_mut()) else {
                    let _ = tx.send(
                        "ERRO sem sessão ou sem device (CONECTAR e OMEMO_INICIAR primeiro)"
                            .to_string(),
                    );
                    continue;
                };
                contador_iq += 1;
                let id_dl = format!("omemo-ler-lista-{contador_iq}");
                let leitura = ler_no_pep(t, &id_dl, Some(&contato), &pep::no_devicelist())
                    .and_then(|payload| {
                        d.registrar_devicelist(&contato, &payload)
                            .map_err(|e| format!("registrar a devicelist: {e}"))
                    });
                let resultado = leitura.and_then(|ids| {
                    for device_id in &ids {
                        contador_iq += 1;
                        let id_b = format!("omemo-ler-bundle-{contador_iq}");
                        let payload =
                            ler_no_pep(t, &id_b, Some(&contato), &pep::no_bundle(*device_id))?;
                        d.registrar_bundle(&contato, *device_id, &payload)
                            .map_err(|e| format!("registrar o bundle de {device_id}: {e}"))?;
                    }
                    let sem = d.dispositivos_sem_sessao(&contato);
                    Ok(format!("OK {} {}", csv(&ids), csv(&sem)))
                });
                resultado.unwrap_or_else(|e| format!("ERRO {e}"))
            }
            Comando::OmemoCifrar(para, id_msg, texto) => match device.as_mut() {
                Some(d) => match d.cifrar(&para, &texto, &id_msg) {
                    Ok((stanza, cobertura)) => {
                        format!("OK {} {}", serializar(&stanza), csv(&cobertura.contato))
                    }
                    Err(e) => format!("ERRO cifrar: {e}"),
                },
                None => "ERRO device não iniciado (OMEMO_INICIAR primeiro)".to_string(),
            },
            Comando::OmemoDecifrar(de, stanza) => match device.as_mut() {
                Some(d) => match d.decifrar(&de, &stanza) {
                    Ok(texto) => format!("OK {}", Base64.encode(texto)),
                    Err(e) => format!("ERRO decifrar: {e}"),
                },
                None => "ERRO device não iniciado (OMEMO_INICIAR primeiro)".to_string(),
            },
            Comando::Enviar(el) => match transporte.as_mut() {
                Some(t) => match bloquear(t.enviar(el)) {
                    Ok(()) => "OK".to_string(),
                    Err(e) => format!("ERRO {e}"),
                },
                None => "ERRO sem sessão (CONECTAR primeiro)".to_string(),
            },
            Comando::Proximo => match transporte.as_mut() {
                Some(t) => formatar_evento(bloquear(t.proximo())),
                None => "ERRO sem sessão (CONECTAR primeiro)".to_string(),
            },
            Comando::Fechar => {
                if let Some(t) = transporte.as_mut() {
                    bloquear(t.fechar());
                }
                "OK".to_string()
            }
            Comando::Derrubar => {
                transporte = None;
                "OK".to_string()
            }
        };
        if tx.send(resposta).is_err() {
            return;
        }
    }
}

// ————————————————— O protocolo de linhas —————————————————

fn b64_texto(s: &str) -> Result<String, String> {
    let bytes = Base64.decode(s).map_err(|e| format!("base64: {e}"))?;
    String::from_utf8(bytes).map_err(|e| format!("utf8: {e}"))
}

fn fabrica_do_arquivo(caminho: &str) -> Result<FabricaNativa, String> {
    let der = std::fs::read(caminho).map_err(|e| format!("ler a CA em {caminho}: {e}"))?;
    FabricaNativa::do_ca_der(&der).map_err(|e| e.to_string())
}

fn config(
    jid: &str,
    senha_b64: &str,
    endpoint: &str,
    recurso: Option<&str>,
    retomada: Option<RetomadaSm>,
) -> Result<ConfigConexao, String> {
    Ok(ConfigConexao {
        jid: BareJid::from_str(jid).map_err(|e| format!("jid inválido: {e}"))?,
        senha: b64_texto(senha_b64)?,
        endpoint: endpoint.to_string(),
        recurso: recurso.map(str::to_string),
        retomada,
    })
}

fn main() {
    let stdin = std::io::stdin();
    let mut linhas = BufReader::new(stdin.lock()).lines();
    let stdout = std::io::stdout();
    let mut saida = stdout.lock();

    let (tx_cmd, rx_cmd) = channel::<Comando>();
    let (tx_resp, rx_resp) = channel::<String>();
    let fio = std::thread::spawn(move || sessao(rx_cmd, tx_resp));

    let mut suja = false;
    while let Some(Ok(linha)) = linhas.next() {
        let partes: Vec<&str> = linha.split_whitespace().collect();
        if partes.is_empty() {
            continue;
        }
        let resposta: String = match partes[0] {
            "SAIR" => break,
            _ if suja => "ERRO sessao-esgotada (prazo estourado; descarte a sessão)".to_string(),
            "CONECTAR" if partes.len() == 6 => {
                let recurso = (partes[4] != "-").then_some(partes[4]);
                match (
                    fabrica_do_arquivo(partes[5]),
                    config(partes[1], partes[2], partes[3], recurso, None),
                ) {
                    (Ok(f), Ok(cfg)) => {
                        let _ = tx_cmd.send(Comando::Conectar(f, cfg));
                        rx_resp.recv().unwrap_or_else(|_| "ERRO a sessão morreu".to_string())
                    }
                    (Err(e), _) | (_, Err(e)) => format!("ERRO {e}"),
                }
            }
            "RETOMAR" if partes.len() == 8 => {
                let retomada = (|| -> Result<RetomadaSm, String> {
                    Ok(RetomadaSm {
                        previd: partes[5].to_string(),
                        h: partes[6].parse().map_err(|_| "h inválido".to_string())?,
                        jid_completo: FullJid::from_str(partes[7])
                            .map_err(|e| format!("jid completo inválido: {e}"))?,
                    })
                })();
                match (
                    fabrica_do_arquivo(partes[4]),
                    config(partes[1], partes[2], partes[3], None, retomada.ok()),
                ) {
                    (Ok(f), Ok(cfg)) => {
                        let _ = tx_cmd.send(Comando::Conectar(f, cfg));
                        rx_resp.recv().unwrap_or_else(|_| "ERRO a sessão morreu".to_string())
                    }
                    (Err(e), _) | (_, Err(e)) => format!("ERRO {e}"),
                }
            }
            "ENVIAR" if partes.len() == 2 => {
                let xml = b64_texto(partes[1]).and_then(|texto| {
                    Element::from_reader(&mut Cursor::new(texto.as_bytes()))
                        .map_err(|e| format!("xml: {e}"))
                });
                match xml {
                    Ok(el) => {
                        let _ = tx_cmd.send(Comando::Enviar(el));
                        rx_resp.recv().unwrap_or_else(|_| "ERRO a sessão morreu".to_string())
                    }
                    Err(e) => format!("ERRO {e}"),
                }
            }
            "PROXIMO" if partes.len() == 2 => {
                let ms: u64 = partes[1].parse().unwrap_or(15_000);
                let _ = tx_cmd.send(Comando::Proximo);
                match rx_resp.recv_timeout(Duration::from_millis(ms)) {
                    Ok(r) => r,
                    Err(_) => {
                        suja = true;
                        "ESGOTADO".to_string()
                    }
                }
            }
            "FECHAR" => {
                let _ = tx_cmd.send(Comando::Fechar);
                rx_resp.recv().unwrap_or_else(|_| "ERRO a sessão morreu".to_string())
            }
            "DERRUBAR" => {
                let _ = tx_cmd.send(Comando::Derrubar);
                rx_resp.recv().unwrap_or_else(|_| "ERRO a sessão morreu".to_string())
            }
            "OMEMO_INICIAR" if partes.len() == 1 => {
                let _ = tx_cmd.send(Comando::OmemoIniciar);
                rx_resp.recv().unwrap_or_else(|_| "ERRO a sessão morreu".to_string())
            }
            "OMEMO_PUBLICAR" if partes.len() == 1 => {
                let _ = tx_cmd.send(Comando::OmemoPublicar);
                rx_resp.recv().unwrap_or_else(|_| "ERRO a sessão morreu".to_string())
            }
            "OMEMO_LER" if partes.len() == 2 => {
                match BareJid::from_str(partes[1]) {
                    Ok(jid) => {
                        let _ = tx_cmd.send(Comando::OmemoLer(jid));
                        rx_resp.recv().unwrap_or_else(|_| "ERRO a sessão morreu".to_string())
                    }
                    Err(e) => format!("ERRO jid inválido: {e}"),
                }
            }
            "OMEMO_CIFRAR" if partes.len() == 4 => {
                let cmd = BareJid::from_str(partes[1])
                    .map_err(|e| format!("jid inválido: {e}"))
                    .and_then(|jid| {
                        b64_texto(partes[3]).map(|texto| Comando::OmemoCifrar(jid, partes[2].to_string(), texto))
                    });
                match cmd {
                    Ok(c) => {
                        let _ = tx_cmd.send(c);
                        rx_resp.recv().unwrap_or_else(|_| "ERRO a sessão morreu".to_string())
                    }
                    Err(e) => format!("ERRO {e}"),
                }
            }
            "OMEMO_DECIFRAR" if partes.len() == 3 => {
                let cmd = BareJid::from_str(partes[1])
                    .map_err(|e| format!("jid inválido: {e}"))
                    .and_then(|jid| {
                        b64_texto(partes[2]).and_then(|texto| {
                            Element::from_reader(&mut Cursor::new(texto.as_bytes()))
                                .map(|el| Comando::OmemoDecifrar(jid, el))
                                .map_err(|e| format!("xml: {e}"))
                        })
                    });
                match cmd {
                    Ok(c) => {
                        let _ = tx_cmd.send(c);
                        rx_resp.recv().unwrap_or_else(|_| "ERRO a sessão morreu".to_string())
                    }
                    Err(e) => format!("ERRO {e}"),
                }
            }
            outro => format!("ERRO comando desconhecido: {outro}"),
        };
        let _ = writeln!(saida, "{resposta}");
        let _ = saida.flush();
    }
    drop(tx_cmd);
    let _ = fio.join();
}
