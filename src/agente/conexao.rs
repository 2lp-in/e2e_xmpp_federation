//! Transporte do agente: TCP com prazo curto de leitura,
//! subida STARTTLS e TLS direto, com o certificado validado
//! contra a raiz da bancada — nunca contra as raízes do
//! sistema.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rustls::pki_types::{CertificateDer, ServerName};
use rustls::{ClientConfig, RootCertStore};

use super::stanza::LeitorXml;

pub struct Conexao {
    pub leitor: LeitorXml<Box<dyn Read + Send>>,
    pub escritor: Box<dyn Write + Send>,
    /// Um clone do socket em claro, guardado pra subida
    /// STARTTLS (o TLS sobe sobre outro descritor do mesmo
    /// socket; leitor e escritor antigos são descartados).
    pub soquete: Option<TcpStream>,
}

impl Conexao {
    pub fn escrever(&mut self, s: &str) -> std::io::Result<()> {
        self.escritor.write_all(s.as_bytes())?;
        self.escritor.flush()
    }
}

pub fn raiz_de_der(ca_der: &[u8]) -> Result<RootCertStore, String> {
    let mut store = RootCertStore::empty();
    store
        .add(CertificateDer::from(ca_der.to_vec()))
        .map_err(|e| format!("CA da bancada recusada: {e}"))?;
    Ok(store)
}

pub fn conectar_tcp(host: &str, porta: u16, timeout: Duration) -> std::io::Result<TcpStream> {
    let sock = TcpStream::connect((host, porta))?;
    let _ = sock.set_read_timeout(Some(Duration::from_millis(50)));
    let _ = sock.set_write_timeout(Some(timeout));
    let _ = sock.set_nodelay(true);
    Ok(sock)
}

type FluxoTls = rustls::StreamOwned<rustls::ClientConnection, TcpStream>;

fn dividir_tls(tls: FluxoTls) -> (Box<dyn Read + Send>, Box<dyn Write + Send>) {
    // Leitura e escrita com donos separados sobre o mesmo
    // stream TLS, via Mutex compartilhado (o protocolo é
    // lock-step, a contenção é a de uma chamada por vez).
    struct L(Arc<Mutex<FluxoTls>>);
    impl Read for L {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().read(buf)
        }
    }
    struct E(Arc<Mutex<FluxoTls>>);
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

/// Sobe o TLS sobre o socket já conectado, com SNI do
/// domínio e validação contra a raiz dada.
pub fn subir_tls(sock: TcpStream, dominio: &str, raiz: RootCertStore) -> Result<Conexao, String> {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let config = ClientConfig::builder_with_provider(Arc::new(
        rustls::crypto::aws_lc_rs::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .map_err(|e| format!("versões TLS recusadas: {e}"))?
    .with_root_certificates(raiz)
    .with_no_client_auth();
    let nome = ServerName::try_from(dominio.to_string())
        .map_err(|e| format!("nome de servidor inválido: {e}"))?;
    let conn = rustls::ClientConnection::new(Arc::new(config), nome)
        .map_err(|e| format!("conexão TLS recusada: {e}"))?;
    let mut tls = FluxoTls::new(conn, sock);
    // Handshake com prazo folgado: o complete_io trata timeout
    // curto de leitura como erro fatal. Depois do handshake, o
    // socket volta ao prazo curto que o laço de espera usa.
    let _ = tls.sock.set_read_timeout(Some(Duration::from_secs(5)));
    tls.conn
        .complete_io(&mut tls.sock)
        .map_err(|e| format!("handshake TLS falhou: {e}"))?;
    let _ = tls.sock.set_read_timeout(Some(Duration::from_millis(50)));
    let (r, w) = dividir_tls(tls);
    Ok(Conexao {
        leitor: LeitorXml::new(r),
        escritor: w,
        soquete: None,
    })
}

/// Uma conexão em claro (pré-STARTTLS), com leitor e
/// escritor separados sobre o mesmo socket.
pub fn conexao_clara(sock: TcpStream) -> Conexao {
    let leitor_sock = sock.try_clone().expect("clone do socket");
    let reserva = sock.try_clone().expect("clone do socket");
    Conexao {
        leitor: LeitorXml::new(Box::new(leitor_sock) as Box<dyn Read + Send>),
        escritor: Box::new(sock) as Box<dyn Write + Send>,
        soquete: Some(reserva),
    }
}
