//! O DNS de bancada compartilhado (ticket #11): a
//! tabela de registros SRV/A e o respondedor UDP em
//! 127.0.0.1:53 que os servidores sob teste enxergam
//! pelo `resolv.conf` bind-montado no namespace de
//! cada um.
//!
//! Nasceu dentro do driver do Burburinho (#9) e virou
//! componente da bancada na rodada inaugural: com dois
//! SUTs federando, a rodada cria **uma** tabela e
//! **um** respondedor, e cada driver registra nela os
//! próprios SRV/A ao provisionar. Um respondedor só
//! por rodada — com `SO_REUSEADDR`, dois respondedores
//! na porta 53 dividiriam as consultas entre tabelas
//! diferentes.

use crate::driver::ErroDriver;
use std::collections::{HashMap, HashSet};
use std::net::UdpSocket;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// A tabela do DNS de bancada: os registros SRV que a
/// rodada registra e os nomes que resolvem pra
/// 127.0.0.1 em consulta A. Viva durante a rodada,
/// lida a cada consulta pelo respondedor. O cabo é
/// compartilhável entre os drivers e a rodada.
#[derive(Clone, Default)]
pub struct TabelaDns {
    inner: Arc<Mutex<Tabela>>,
}

#[derive(Default)]
struct Tabela {
    srv: HashMap<String, Vec<(String, u16)>>,
    a: HashSet<String>,
}

impl TabelaDns {
    pub fn nova() -> TabelaDns {
        TabelaDns::default()
    }

    /// Registra os SRV de um domínio da rodada:
    /// `_xmpp-server` sempre, `_xmpps-server` quando o
    /// servidor tem s2s em TLS direto (o Prosody 0.12
    /// não tem — registrar a porta errada faria o par
    /// tentar o protocolo errado). O domínio e o alvo
    /// entram na tabela de A.
    pub fn registrar_srv(
        &self,
        dominio: &str,
        alvo: &str,
        porta_starttls: u16,
        porta_direta: Option<u16>,
    ) {
        let mut t = self.inner.lock().unwrap();
        t.srv.insert(
            format!("_xmpp-server._tcp.{dominio}"),
            vec![(alvo.to_string(), porta_starttls)],
        );
        if let Some(direta) = porta_direta {
            t.srv.insert(
                format!("_xmpps-server._tcp.{dominio}"),
                vec![(alvo.to_string(), direta)],
            );
        }
        t.a.insert(dominio.to_string());
        t.a.insert(alvo.to_string());
    }

    /// Registra um nome que resolve pra 127.0.0.1.
    pub fn registrar_a(&self, nome: &str) {
        self.inner.lock().unwrap().a.insert(nome.to_string());
    }

    /// O primeiro alvo SRV `_xmpp-server` registrado
    /// pra um domínio, se houver: é de onde o driver do
    /// Prosody tira o `local-data` do libunbound dele
    /// (ver `docs/rodada-inaugural.md`).
    pub fn srv_de(&self, dominio: &str) -> Option<(String, u16)> {
        let t = self.inner.lock().unwrap();
        t.srv
            .get(&format!("_xmpp-server._tcp.{dominio}"))
            .and_then(|alvos| alvos.first().cloned())
    }

    /// O primeiro alvo SRV `_xmpps-server` (s2s em TLS
    /// direto) registrado pra um domínio, se houver.
    pub fn srv_direto_de(&self, dominio: &str) -> Option<(String, u16)> {
        let t = self.inner.lock().unwrap();
        t.srv
            .get(&format!("_xmpps-server._tcp.{dominio}"))
            .and_then(|alvos| alvos.first().cloned())
    }
}

/// O respondedor DNS mínimo da bancada (UDP
/// 127.0.0.1:53): responde SRV da tabela, A dos nomes
/// conhecidos e NXDOMAIN pro resto — o desenho medido
/// na bancada de federação do próprio Burburinho.
pub struct DnsBancada {
    parar: Arc<AtomicBool>,
    fio: Option<std::thread::JoinHandle<()>>,
}

impl DnsBancada {
    pub fn iniciar(tabela: &TabelaDns) -> Result<DnsBancada, ErroDriver> {
        let tabela = tabela.inner.clone();
        let ouvinte = socket_udp_bancada()?;
        ouvinte
            .set_read_timeout(Some(Duration::from_millis(200)))
            .map_err(|e| ErroDriver::Provisionamento(format!("dns de bancada: {e}")))?;
        let parar = Arc::new(AtomicBool::new(false));
        let parar_fio = parar.clone();
        let fio = std::thread::spawn(move || {
            let mut buf = [0u8; 2048];
            while !parar_fio.load(Ordering::SeqCst) {
                match ouvinte.recv_from(&mut buf) {
                    Ok((n, cliente)) => {
                        if let Some(resp) = responder_consulta(&buf[..n], &tabela) {
                            responder_ao_cliente(cliente, &resp);
                        }
                    }
                    Err(_) => {
                        // Timeout da leitura ou erro
                        // transitório: quem manda parar é a
                        // bandeira.
                        std::thread::sleep(Duration::from_millis(10));
                    }
                }
            }
        });
        Ok(DnsBancada {
            parar,
            fio: Some(fio),
        })
    }

    pub fn parar(&mut self) {
        self.parar.store(true, Ordering::SeqCst);
        if let Some(fio) = self.fio.take() {
            let _ = fio.join();
        }
    }
}

impl Drop for DnsBancada {
    fn drop(&mut self) {
        self.parar();
    }
}

/// Um soquete UDP amarrado em 127.0.0.1:53 com
/// SO_REUSEADDR — o respondedor e os soquetes de
/// resposta dividem a porta, como no respondedor em
/// Perl da bancada do Burburinho.
fn socket_udp_bancada() -> Result<UdpSocket, ErroDriver> {
    let sock = socket2::Socket::new(
        socket2::Domain::IPV4,
        socket2::Type::DGRAM,
        Some(socket2::Protocol::UDP),
    )
    .map_err(|e| ErroDriver::Provisionamento(format!("dns de bancada: {e}")))?;
    sock.set_reuse_address(true)
        .map_err(|e| ErroDriver::Provisionamento(format!("dns de bancada: {e}")))?;
    sock.bind(
        &"127.0.0.1:53"
            .parse::<std::net::SocketAddr>()
            .unwrap()
            .into(),
    )
    .map_err(|e| ErroDriver::Provisionamento(format!("dns de bancada na porta 53: {e}")))?;
    Ok(sock.into())
}

/// Devolve a resposta por um soquete CONECTADO ao
/// cliente, amarrado na mesma 53: nesta VM o envio UDP
/// sem conexão é barrado (EPERM medido), e o conectado
/// passa — fato medido pela bancada de federação do
/// Burburinho e registrado em `docs/burburinho.md`.
fn responder_ao_cliente(cliente: std::net::SocketAddr, resp: &[u8]) {
    let Ok(sock) = socket2::Socket::new(
        socket2::Domain::IPV4,
        socket2::Type::DGRAM,
        Some(socket2::Protocol::UDP),
    ) else {
        return;
    };
    if sock.set_reuse_address(true).is_err() {
        return;
    }
    if sock
        .bind(
            &"127.0.0.1:53"
                .parse::<std::net::SocketAddr>()
                .unwrap()
                .into(),
        )
        .is_err()
    {
        return;
    }
    if sock.connect(&cliente.into()).is_err() {
        return;
    }
    let _ = sock.send(resp);
}

/// Monta a resposta de uma consulta a partir da
/// tabela: SRV registrado responde com os alvos; SRV
/// de domínio da bancada sem aquele sabor responde
/// vazio (NOERROR); A de nome conhecido responde
/// 127.0.0.1; AAAA de nome conhecido responde vazio
/// (sem IPv6 na bancada); nome desconhecido é
/// NXDOMAIN.
fn responder_consulta(pacote: &[u8], tabela: &Arc<Mutex<Tabela>>) -> Option<Vec<u8>> {
    if pacote.len() < 12 {
        return None;
    }
    let mut pos = 12;
    let mut rotulos: Vec<String> = Vec::new();
    loop {
        let n = *pacote.get(pos)? as usize;
        pos += 1;
        if n == 0 {
            break;
        }
        if n & 0xC0 != 0 {
            return None;
        }
        let fim = pos.checked_add(n)?;
        rotulos.push(std::str::from_utf8(pacote.get(pos..fim)?).ok()?.to_string());
        pos = fim;
    }
    let qtype = u16::from_be_bytes([*pacote.get(pos)?, *pacote.get(pos + 1)?]);
    let qclass = u16::from_be_bytes([*pacote.get(pos + 2)?, *pacote.get(pos + 3)?]);
    let pergunta = pacote.get(12..pos + 4)?;
    let nome = rotulos.join(".").to_lowercase();

    let tabela = tabela.lock().unwrap();
    let conhecido = tabela.a.contains(&nome)
        || tabela.srv.contains_key(&nome)
        || tabela.srv.keys().any(|k| k.ends_with(&format!(".{nome}")));
    let mut rcode: u16 = 0;
    let mut respostas: Vec<(u16, Vec<u8>)> = Vec::new();
    match qtype {
        33 => {
            if let Some(alvos) = tabela.srv.get(&nome) {
                for (alvo, porta) in alvos {
                    let mut rdata = Vec::new();
                    rdata.extend_from_slice(&0u16.to_be_bytes());
                    rdata.extend_from_slice(&5u16.to_be_bytes());
                    rdata.extend_from_slice(&porta.to_be_bytes());
                    for rotulo in alvo.split('.') {
                        rdata.push(rotulo.len() as u8);
                        rdata.extend_from_slice(rotulo.as_bytes());
                    }
                    rdata.push(0);
                    respostas.push((33, rdata));
                }
            } else if !conhecido {
                rcode = 3;
            }
        }
        1 => {
            if tabela.a.contains(&nome) {
                respostas.push((1, vec![127, 0, 0, 1]));
            } else if !conhecido {
                rcode = 3;
            }
        }
        _ => {
            if !conhecido {
                rcode = 3;
            }
        }
    }

    let mut out = Vec::with_capacity(512);
    out.extend_from_slice(&pacote[0..2]);
    out.extend_from_slice(&(0x8180u16 | rcode).to_be_bytes());
    out.extend_from_slice(&1u16.to_be_bytes());
    out.extend_from_slice(&(respostas.len() as u16).to_be_bytes());
    out.extend_from_slice(&[0, 0, 0, 0]);
    out.extend_from_slice(pergunta);
    for (tipo, rdata) in &respostas {
        out.extend_from_slice(&[0xC0, 0x0C]);
        out.extend_from_slice(&tipo.to_be_bytes());
        out.extend_from_slice(&qclass.to_be_bytes());
        out.extend_from_slice(&60u32.to_be_bytes());
        out.extend_from_slice(&(rdata.len() as u16).to_be_bytes());
        out.extend_from_slice(rdata);
    }
    Some(out)
}
