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
use cochicho_core::{
    CanalMensagens, ConfigConexao, ErroTransporte, EventoFio, FabricaCanal, NonzaSm, RetomadaSm,
    TransporteWebSocket, TransporteXmpp,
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

fn sessao(rx: Receiver<Comando>, tx: Sender<String>) {
    let mut transporte: Option<TransporteWebSocket<FabricaNativa>> = None;
    while let Ok(cmd) = rx.recv() {
        let resposta = match cmd {
            Comando::Conectar(fabrica, cfg) => {
                let mut t = TransporteWebSocket::new(fabrica);
                match bloquear(t.conectar(&cfg)) {
                    Ok(jid) => {
                        transporte = Some(t);
                        format!("OK {jid}")
                    }
                    Err(e) => format!("ERRO {e}"),
                }
            }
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
            outro => format!("ERRO comando desconhecido: {outro}"),
        };
        let _ = writeln!(saida, "{resposta}");
        let _ = saida.flush();
    }
    drop(tx_cmd);
    let _ = fio.join();
}
