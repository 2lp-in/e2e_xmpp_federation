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

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::SocketAddr;

    /// Monta uma consulta crua (id, nome, qtype,
    /// classe IN) como um resolvedor mandaria.
    fn consulta(id: u16, nome: &str, qtype: u16) -> Vec<u8> {
        let mut p = Vec::new();
        p.extend_from_slice(&id.to_be_bytes());
        p.extend_from_slice(&0x0100u16.to_be_bytes());
        p.extend_from_slice(&1u16.to_be_bytes());
        p.extend_from_slice(&[0, 0, 0, 0, 0, 0]);
        for rotulo in nome.split('.') {
            p.push(rotulo.len() as u8);
            p.extend_from_slice(rotulo.as_bytes());
        }
        p.push(0);
        p.extend_from_slice(&qtype.to_be_bytes());
        p.extend_from_slice(&1u16.to_be_bytes());
        p
    }

    /// A tabela padrão das sondas: alfa com TLS
    /// direto, beta sem.
    fn tabela_padrao() -> TabelaDns {
        let t = TabelaDns::nova();
        t.registrar_srv("alfa.test", "srv.alfa.test", 5269, Some(5270));
        t.registrar_srv("beta.test", "srv.beta.test", 5269, None);
        t
    }

    fn responder(t: &TabelaDns, pacote: &[u8]) -> Option<Vec<u8>> {
        responder_consulta(pacote, &t.inner)
    }

    /// (id, flags, qd, an) do cabeçalho da resposta.
    fn cabecalho(resp: &[u8]) -> (u16, u16, u16, u16) {
        (
            u16::from_be_bytes([resp[0], resp[1]]),
            u16::from_be_bytes([resp[2], resp[3]]),
            u16::from_be_bytes([resp[4], resp[5]]),
            u16::from_be_bytes([resp[6], resp[7]]),
        )
    }

    /// As respostas já fatiadas em (tipo, classe,
    /// ttl, rdata), pulando o eco da pergunta.
    fn respostas(resp: &[u8]) -> Vec<(u16, u16, u32, Vec<u8>)> {
        let mut pos = 12;
        loop {
            let n = resp[pos] as usize;
            pos += 1;
            if n == 0 {
                break;
            }
            pos += n;
        }
        pos += 4;
        let (_, _, _, an) = cabecalho(resp);
        let mut out = Vec::new();
        for _ in 0..an {
            assert_eq!(&resp[pos..pos + 2], &[0xC0, 0x0C], "nome por ponteiro");
            pos += 2;
            let tipo = u16::from_be_bytes([resp[pos], resp[pos + 1]]);
            let classe = u16::from_be_bytes([resp[pos + 2], resp[pos + 3]]);
            let ttl =
                u32::from_be_bytes([resp[pos + 4], resp[pos + 5], resp[pos + 6], resp[pos + 7]]);
            let rdlen = u16::from_be_bytes([resp[pos + 8], resp[pos + 9]]) as usize;
            pos += 10;
            out.push((tipo, classe, ttl, resp[pos..pos + rdlen].to_vec()));
            pos += rdlen;
        }
        assert_eq!(pos, resp.len(), "sem sobra no fim da resposta");
        out
    }

    /// O nome em formato de fio, como vai no rdata SRV.
    fn nome_fio(nome: &str) -> Vec<u8> {
        let mut v = Vec::new();
        for rotulo in nome.split('.') {
            v.push(rotulo.len() as u8);
            v.extend_from_slice(rotulo.as_bytes());
        }
        v.push(0);
        v
    }

    fn rdata_srv(alvo: &str, porta: u16) -> Vec<u8> {
        let mut v = Vec::new();
        v.extend_from_slice(&0u16.to_be_bytes());
        v.extend_from_slice(&5u16.to_be_bytes());
        v.extend_from_slice(&porta.to_be_bytes());
        v.extend_from_slice(&nome_fio(alvo));
        v
    }

    #[test]
    fn srv_starttls_responde_byte_a_byte() {
        let t = tabela_padrao();
        let q = consulta(0xBEEF, "_xmpp-server._tcp.alfa.test", 33);
        let resp = responder(&t, &q).expect("tem resposta");
        assert_eq!(cabecalho(&resp), (0xBEEF, 0x8180, 1, 1));
        assert_eq!(&resp[12..q.len()], &q[12..], "a pergunta volta ecoada");
        assert_eq!(
            respostas(&resp),
            vec![(33, 1, 60, rdata_srv("srv.alfa.test", 5269))]
        );
    }

    #[test]
    fn srv_direto_responde_a_porta_direta() {
        let t = tabela_padrao();
        let q = consulta(7, "_xmpps-server._tcp.alfa.test", 33);
        let resp = responder(&t, &q).expect("tem resposta");
        assert_eq!(cabecalho(&resp), (7, 0x8180, 1, 1));
        assert_eq!(
            respostas(&resp),
            vec![(33, 1, 60, rdata_srv("srv.alfa.test", 5270))]
        );
    }

    #[test]
    fn srv_de_dominio_conhecido_sem_o_sabor_e_noerror_vazio() {
        // O domínio em si é conhecido (está no
        // conjunto A e tem o outro SRV): SRV sobre o
        // nome do domínio não é NXDOMAIN, é NOERROR
        // sem respostas.
        let t = tabela_padrao();
        let q = consulta(9, "beta.test", 33);
        let resp = responder(&t, &q).expect("tem resposta");
        assert_eq!(cabecalho(&resp), (9, 0x8180, 1, 0));
    }

    #[test]
    fn a_para_o_proprio_nome_srv_e_noerror_vazio() {
        // O nome do SRV é conhecido SÓ pela chave da
        // tabela SRV (não está no conjunto A nem é
        // sufixo de chave): A sobre ele é NOERROR
        // vazio, não NXDOMAIN — é o disjunto do meio
        // de `conhecido` trabalhando sozinho.
        let t = tabela_padrao();
        let q = consulta(16, "_xmpp-server._tcp.alfa.test", 1);
        let resp = responder(&t, &q).expect("tem resposta");
        assert_eq!(cabecalho(&resp), (16, 0x8180, 1, 0));
    }

    #[test]
    fn srv_para_o_alvo_sem_srv_proprio_e_noerror_vazio() {
        // O alvo é conhecido SÓ pelo conjunto A (não
        // tem SRV próprio nem é sufixo de chave): SRV
        // sobre ele é NOERROR vazio — o primeiro
        // disjunto de `conhecido` trabalhando sozinho.
        let t = tabela_padrao();
        let q = consulta(17, "srv.alfa.test", 33);
        let resp = responder(&t, &q).expect("tem resposta");
        assert_eq!(cabecalho(&resp), (17, 0x8180, 1, 0));
    }

    #[test]
    fn srv_de_dominio_desconhecido_e_nxdomain() {
        let t = tabela_padrao();
        let q = consulta(10, "_xmpp-server._tcp.zzz.test", 33);
        let resp = responder(&t, &q).expect("tem resposta");
        assert_eq!(cabecalho(&resp), (10, 0x8183, 1, 0), "flags com rcode 3");
    }

    #[test]
    fn a_conhecido_responde_loopback_com_ttl_60() {
        let t = tabela_padrao();
        let q = consulta(11, "alfa.test", 1);
        let resp = responder(&t, &q).expect("tem resposta");
        assert_eq!(cabecalho(&resp), (11, 0x8180, 1, 1));
        assert_eq!(respostas(&resp), vec![(1, 1, 60, vec![127, 0, 0, 1])]);
    }

    #[test]
    fn a_desconhecido_e_nxdomain() {
        let t = tabela_padrao();
        let q = consulta(12, "naoexiste.test", 1);
        let resp = responder(&t, &q).expect("tem resposta");
        assert_eq!(cabecalho(&resp), (12, 0x8183, 1, 0));
    }

    #[test]
    fn qtype_outro_em_nome_conhecido_e_noerror_vazio_e_desconhecido_nxdomain() {
        let t = tabela_padrao();
        let q = consulta(13, "alfa.test", 28);
        let resp = responder(&t, &q).expect("tem resposta");
        assert_eq!(
            cabecalho(&resp),
            (13, 0x8180, 1, 0),
            "AAAA sem IPv6 na bancada"
        );
        let q = consulta(14, "naoexiste.test", 28);
        let resp = responder(&t, &q).expect("tem resposta");
        assert_eq!(cabecalho(&resp), (14, 0x8183, 1, 0));
    }

    #[test]
    fn nome_em_caixa_mista_resolve_e_ecoa_a_pergunta_original() {
        let t = tabela_padrao();
        let q = consulta(15, "_Xmpp-Server._Tcp.ALFA.test", 33);
        let resp = responder(&t, &q).expect("tem resposta");
        assert_eq!(cabecalho(&resp), (15, 0x8180, 1, 1));
        assert_eq!(&resp[12..q.len()], &q[12..], "o eco preserva a caixa");
        assert_eq!(
            respostas(&resp),
            vec![(33, 1, 60, rdata_srv("srv.alfa.test", 5269))]
        );
    }

    #[test]
    fn pacotes_truncados_e_ponteiro_na_pergunta_nao_tem_resposta() {
        let t = tabela_padrao();
        // Cabeçalho incompleto.
        assert_eq!(responder(&t, &[0u8; 11]), None);
        // Só o cabeçalho, sem pergunta.
        assert_eq!(responder(&t, &consulta(1, "a", 1)[..12]), None);
        // Rótulo que promete mais do que o pacote tem.
        let mut q = consulta(2, "alfa.test", 1);
        q[12] = 60;
        assert_eq!(responder(&t, &q), None);
        // Ponteiro de compressão na pergunta.
        let mut q = consulta(3, "alfa.test", 1);
        q[12] = 0xC0;
        q[13] = 0x0C;
        assert_eq!(responder(&t, &q), None);
        // Nome completo mas sem os 4 bytes de tipo/classe.
        let q = consulta(4, "alfa.test", 1);
        assert_eq!(responder(&t, &q[..q.len() - 2]), None);
    }

    #[test]
    fn srv_de_sem_direto_devolve_o_starttls_e_direto_devolve_none() {
        let t = tabela_padrao();
        assert_eq!(
            t.srv_de("beta.test"),
            Some(("srv.beta.test".to_string(), 5269))
        );
        assert_eq!(t.srv_direto_de("beta.test"), None);
    }

    #[test]
    fn srv_de_com_direto_continua_devolvendo_o_starttls() {
        let t = tabela_padrao();
        assert_eq!(
            t.srv_de("alfa.test"),
            Some(("srv.alfa.test".to_string(), 5269))
        );
        assert_eq!(
            t.srv_direto_de("alfa.test"),
            Some(("srv.alfa.test".to_string(), 5270))
        );
    }

    #[test]
    fn srv_de_de_dominio_sem_registro_e_none() {
        let t = tabela_padrao();
        assert_eq!(t.srv_de("zzz.test"), None);
        assert_eq!(t.srv_direto_de("zzz.test"), None);
    }

    #[test]
    fn registrar_a_isolado_resolve_a_sem_criar_srv() {
        let t = TabelaDns::nova();
        t.registrar_a("solto.test");
        let q = consulta(21, "solto.test", 1);
        let resp = responder(&t, &q).expect("tem resposta");
        assert_eq!(respostas(&resp), vec![(1, 1, 60, vec![127, 0, 0, 1])]);
        assert_eq!(t.srv_de("solto.test"), None);
    }

    /// Sonda o respondedor real por UDP cru: devolve
    /// a resposta com o id esperado, reenviando a
    /// consulta enquanto espera. O soquete do cliente
    /// vai CONECTADO ao respondedor: nesta VM o envio
    /// UDP sem conexão é barrado (o mesmo fato medido
    /// que explica `responder_ao_cliente`).
    fn sondar(cliente: &UdpSocket, pacote: &[u8], id: u16) -> Option<Vec<u8>> {
        let limite = std::time::Instant::now() + Duration::from_secs(3);
        let mut buf = [0u8; 2048];
        while std::time::Instant::now() < limite {
            let _ = cliente.send(pacote);
            match cliente.recv(&mut buf) {
                Ok(n) if n >= 2 && u16::from_be_bytes([buf[0], buf[1]]) == id => {
                    return Some(buf[..n].to_vec());
                }
                _ => continue,
            }
        }
        None
    }

    /// Silêncio: nenhuma resposta em ~1 s de sondas.
    fn silencio(cliente: &UdpSocket, pacote: &[u8]) -> bool {
        let limite = std::time::Instant::now() + Duration::from_millis(1000);
        let mut buf = [0u8; 2048];
        while std::time::Instant::now() < limite {
            let _ = cliente.send(pacote);
            if let Ok(n) = cliente.recv(&mut buf)
                && n > 0
            {
                return false;
            }
        }
        true
    }

    #[test]
    fn respondedor_responde_para_no_parar_e_cala_no_drop() {
        let t = tabela_padrao();
        let cliente = UdpSocket::bind("127.0.0.1:0").expect("cliente UDP");
        cliente
            .set_read_timeout(Some(Duration::from_millis(200)))
            .expect("prazo de leitura");
        let destino: SocketAddr = "127.0.0.1:53".parse().unwrap();
        cliente
            .connect(destino)
            .expect("cliente conecta no respondedor");
        let pacote = consulta(0x1234, "_xmpp-server._tcp.alfa.test", 33);

        let mut dns = DnsBancada::iniciar(&t).expect("respondedor sobe");
        let resp = sondar(&cliente, &pacote, 0x1234).expect("responde ligado");
        assert_eq!(cabecalho(&resp), (0x1234, 0x8180, 1, 1));
        dns.parar();
        assert!(silencio(&cliente, &pacote), "calou depois do parar");

        let dns = DnsBancada::iniciar(&t).expect("respondedor religa");
        assert!(
            sondar(&cliente, &pacote, 0x1234).is_some(),
            "responde religado"
        );
        drop(dns);
        assert!(silencio(&cliente, &pacote), "calou depois do drop");
    }
}
