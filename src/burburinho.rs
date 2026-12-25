//! O driver do Burburinho (ticket #9): o harness
//! descartável do servidor sob teste da casa,
//! implementando o contrato do ticket #5. O desenho mora
//! em `docs/burburinho.md`.
//!
//! A instância é um processo `burburinho serve` por
//! provisionamento — binário construído pela bancada a
//! partir de um commit registrado da fonte — num
//! namespace de montagem privado com o `resolv.conf` da
//! bancada, e com a CA da bancada injetada na loja do
//! sistema dele via `SSL_CERT_FILE`.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Read;
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

use crate::driver::{
    AnuncioDisco, Capacidades, CenarioCertificado, Driver, Enderecos, ErroDriver, LinhaLog, Pedido,
    ProvaDesmontagem,
};
use crate::peer::Rede;
use crate::peer::VarianteCert;
use crate::peer::cert::{CaBancada, folha_autoassinada};
use crate::prosody::consultar_disco_tls_direto;

const USUARIO_SERVICO: &str = "bancada";

/// O commit pinado do Burburinho sob teste. Versão de
/// SUT se pina no harness e só anda por ticket próprio
/// (SPEC-001, "Matriz da onda 1"): ler o HEAD da fonte a
/// cada provisionamento faria do artefato um alvo móvel
/// — a fonte é frente viva, com commits pousando durante
/// a própria rodada (medido na execução do #9: o HEAD
/// andou no meio da suíte e cada commit novo disparava
/// uma construção fria de minutos). `E2E_BURBURINHO_COMMIT`
/// sobrepõe o pino pra rodadas de atualização de versão.
pub const COMMIT_PINADO: &str = "cf818663e775d1f97474cd550bfad1dc354f452a";

static CONTADOR: AtomicU64 = AtomicU64::new(0);

/// De onde vem a CA que emite a folha do Burburinho:
/// própria do driver, ou a `Rede` do peer — a segunda
/// forma é a que deixa a rodada s2s federar por EXTERNAL
/// com uma âncora só pros dois lados (o mesmo desenho do
/// driver do Prosody).
enum FonteCa {
    Propria(Box<CaBancada>),
    DaRede(Arc<Rede>),
}

impl FonteCa {
    fn der(&self) -> Vec<u8> {
        match self {
            FonteCa::Propria(ca) => ca.der.clone(),
            FonteCa::DaRede(rede) => rede.ca_der(),
        }
    }

    fn folha(
        &self,
        dominio: &str,
        cenario: CenarioCertificado,
    ) -> (Vec<rustls::pki_types::CertificateDer<'static>>, rustls::pki_types::PrivateKeyDer<'static>)
    {
        match (self, cenario) {
            (_, CenarioCertificado::Autoassinado) => folha_autoassinada(dominio),
            (FonteCa::Propria(ca), CenarioCertificado::CaBancada) => ca.folha(
                dominio,
                &[
                    rcgen::ExtendedKeyUsagePurpose::ServerAuth,
                    rcgen::ExtendedKeyUsagePurpose::ClientAuth,
                ],
            ),
            (FonteCa::Propria(ca), CenarioCertificado::EstiloLetsEncrypt) => {
                ca.folha(dominio, &[rcgen::ExtendedKeyUsagePurpose::ServerAuth])
            }
            (FonteCa::DaRede(rede), CenarioCertificado::CaBancada) => {
                rede.folha(dominio, VarianteCert::Completo)
            }
            (FonteCa::DaRede(rede), CenarioCertificado::EstiloLetsEncrypt) => {
                rede.folha(dominio, VarianteCert::EstiloLetsEncrypt)
            }
        }
    }
}

/// A tabela do DNS de bancada: os registros SRV que a
/// rodada registra (`registrar_srv`) e os nomes que
/// resolvem pra 127.0.0.1 em consulta A. Viva durante a
/// instância, lida a cada consulta pelo respondedor.
#[derive(Default)]
struct Tabela {
    srv: HashMap<String, Vec<(String, u16)>>,
    a: HashSet<String>,
}

type TabelaSrv = Arc<Mutex<Tabela>>;

/// O respondedor DNS mínimo da bancada (UDP 127.0.0.1:53):
/// responde SRV da tabela, A dos nomes conhecidos e
/// NXDOMAIN pro resto — o desenho medido na bancada de
/// federação do próprio Burburinho.
struct DnsBancada {
    parar: Arc<AtomicBool>,
    fio: Option<std::thread::JoinHandle<()>>,
}

impl DnsBancada {
    fn iniciar(tabela: TabelaSrv) -> Result<DnsBancada, ErroDriver> {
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

    fn parar(&mut self) {
        self.parar.store(true, Ordering::SeqCst);
        if let Some(fio) = self.fio.take() {
            let _ = fio.join();
        }
    }
}

/// Um soquete UDP amarrado em 127.0.0.1:53 com
/// SO_REUSEADDR — o respondedor e os soquetes de resposta
/// dividem a porta, como no respondedor em Perl da
/// bancada do Burburinho.
fn socket_udp_bancada() -> Result<UdpSocket, ErroDriver> {
    let sock = socket2::Socket::new(
        socket2::Domain::IPV4,
        socket2::Type::DGRAM,
        Some(socket2::Protocol::UDP),
    )
    .map_err(|e| ErroDriver::Provisionamento(format!("dns de bancada: {e}")))?;
    sock.set_reuse_address(true)
        .map_err(|e| ErroDriver::Provisionamento(format!("dns de bancada: {e}")))?;
    sock.bind(&"127.0.0.1:53".parse::<std::net::SocketAddr>().unwrap().into())
        .map_err(|e| {
            ErroDriver::Provisionamento(format!("dns de bancada na porta 53: {e}"))
        })?;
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
        .bind(&"127.0.0.1:53".parse::<std::net::SocketAddr>().unwrap().into())
        .is_err()
    {
        return;
    }
    if sock.connect(&cliente.into()).is_err() {
        return;
    }
    let _ = sock.send(resp);
}

/// Monta a resposta de uma consulta a partir da tabela:
/// SRV registrado responde com os alvos; SRV de domínio
/// da bancada sem aquele sabor responde vazio (NOERROR);
/// A de nome conhecido responde 127.0.0.1; AAAA de nome
/// conhecido responde vazio (sem IPv6 na bancada); nome
/// desconhecido é NXDOMAIN.
fn responder_consulta(pacote: &[u8], tabela: &TabelaSrv) -> Option<Vec<u8>> {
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
        rotulos.push(
            std::str::from_utf8(pacote.get(pos..fim)?)
                .ok()?
                .to_string(),
        );
        pos = fim;
    }
    let qtype = u16::from_be_bytes([*pacote.get(pos)?, *pacote.get(pos + 1)?]);
    let qclass = u16::from_be_bytes([*pacote.get(pos + 2)?, *pacote.get(pos + 3)?]);
    let pergunta = pacote.get(12..pos + 4)?;
    let nome = rotulos.join(".").to_lowercase();

    let tabela = tabela.lock().unwrap();
    let conhecido = tabela.a.contains(&nome)
        || tabela.srv.contains_key(&nome)
        || tabela
            .srv
            .keys()
            .any(|k| k.ends_with(&format!(".{nome}")));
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

/// O artefato sob teste: o binário construído de um
/// commit identificado da fonte.
struct Artefato {
    commit: String,
    binario: PathBuf,
    sha256: String,
}

fn comando_texto(prog: &str, args: &[&str], dir: Option<&Path>) -> Result<String, String> {
    let mut cmd = Command::new(prog);
    cmd.args(args);
    if let Some(d) = dir {
        cmd.current_dir(d);
    }
    let saida = cmd
        .output()
        .map_err(|e| format!("{prog} {args:?}: {e}"))?;
    let texto = format!(
        "{}{}",
        String::from_utf8_lossy(&saida.stdout),
        String::from_utf8_lossy(&saida.stderr)
    );
    if saida.status.success() {
        Ok(texto.trim().to_string())
    } else {
        Err(format!(
            "{prog} {args:?} saiu {}: {}",
            saida.status,
            texto.trim()
        ))
    }
}

/// Localiza a fonte do Burburinho: `E2E_BURBURINHO_SRC`,
/// o clone irmão do layout da fábrica, ou o caminho
/// conhecido da fábrica.
fn localizar_fonte() -> Result<PathBuf, ErroDriver> {
    let mut candidatos: Vec<PathBuf> = Vec::new();
    if let Ok(d) = std::env::var("E2E_BURBURINHO_SRC") {
        candidatos.push(PathBuf::from(d));
    }
    candidatos.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .map(|p| p.join("burburinho"))
            .unwrap_or_default(),
    );
    if let Ok(home) = std::env::var("HOME") {
        candidatos.push(PathBuf::from(home).join("workspace/gambi/burburinho"));
    }
    for c in &candidatos {
        if c.join(".git").exists() {
            return Ok(c.clone());
        }
    }
    Err(ErroDriver::Provisionamento(format!(
        "fonte do burburinho não localizada (candidatos: {candidatos:?}); defina E2E_BURBURINHO_SRC"
    )))
}

fn raiz_cache() -> Result<PathBuf, ErroDriver> {
    let base = std::env::var("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|_| {
            std::env::var("HOME").map(|h| PathBuf::from(h).join(".cache"))
        })
        .map_err(|_| ErroDriver::Provisionamento("sem HOME nem XDG_CACHE_HOME".to_string()))?;
    Ok(base.join("e2e-xmpp-federation").join("burburinho"))
}

/// Prepara o artefato: toma o commit pinado (ou o da
/// sobreposição de ambiente), clona a fonte pro cache
/// da bancada (só objetos commitados — a árvore viva da
/// fonte não é tocada), confere o checkout do commit
/// exato e constrói, reaproveitando o cache por commit.
fn preparar_artefato() -> Result<Artefato, ErroDriver> {
    let fonte = localizar_fonte()?;
    let commit = std::env::var("E2E_BURBURINHO_COMMIT")
        .ok()
        .filter(|c| !c.is_empty())
        .unwrap_or_else(|| COMMIT_PINADO.to_string());
    let cache = raiz_cache()?.join(&commit);
    let binario = cache.join("target").join("debug").join("burburinho");
    if !binario.exists() {
        let src = cache.join("src");
        if !src.join(".git").exists() {
            fs::create_dir_all(&cache)
                .map_err(|e| ErroDriver::Provisionamento(format!("cache: {e}")))?;
            comando_texto(
                "git",
                &[
                    "clone",
                    "--local",
                    "--quiet",
                    &fonte.display().to_string(),
                    &src.display().to_string(),
                ],
                None,
            )
            .map_err(ErroDriver::Provisionamento)?;
        }
        comando_texto(
            "git",
            &[
                "-C",
                &src.display().to_string(),
                "checkout",
                "--quiet",
                &commit,
            ],
            None,
        )
        .map_err(ErroDriver::Provisionamento)?;
        // O target da construção é o do cache, fora da
        // árvore clonada: CARGO_TARGET_DIR explícito no
        // comando, pra o binário pousar onde o driver
        // procura — nunca em paradeiro presumido.
        let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
        let saida = Command::new(&cargo)
            .args(["build", "--bin", "burburinho"])
            .current_dir(&src)
            .env("CARGO_TARGET_DIR", cache.join("target"))
            .output()
            .map_err(|e| {
                ErroDriver::Provisionamento(format!(
                    "construindo o burburinho do commit {commit}: cargo build: {e}"
                ))
            })?;
        if !saida.status.success() {
            return Err(ErroDriver::Provisionamento(format!(
                "construindo o burburinho do commit {commit}: cargo build saiu {}: {}",
                saida.status,
                String::from_utf8_lossy(&saida.stderr)
                    .lines()
                    .rev()
                    .take(5)
                    .collect::<Vec<_>>()
                    .join(" | ")
            )));
        }
        if !binario.exists() {
            return Err(ErroDriver::Provisionamento(format!(
                "build terminou sem binário em {}",
                binario.display()
            )));
        }
    }
    let mut sha = Sha256::new();
    let mut arquivo = fs::File::open(&binario)
        .map_err(|e| ErroDriver::Provisionamento(format!("lendo o binário: {e}")))?;
    let mut buf = [0u8; 8192];
    loop {
        let n = arquivo
            .read(&mut buf)
            .map_err(|e| ErroDriver::Provisionamento(format!("lendo o binário: {e}")))?;
        if n == 0 {
            break;
        }
        sha.update(&buf[..n]);
    }
    Ok(Artefato {
        commit,
        binario,
        sha256: format!("{:x}", sha.finalize()),
    })
}

struct Instancia {
    dir: PathBuf,
    config: PathBuf,
    log: PathBuf,
    dominio: String,
    enderecos: Enderecos,
    senha_servico: String,
    contas: HashSet<String>,
    processo: Child,
    dns: DnsBancada,
}

enum Estado {
    NaoProvisionada,
    Provisionada(Box<Instancia>),
    Desmontada,
}

pub struct BurburinhoDriver {
    fonte: FonteCa,
    estado: Estado,
    caps: Capacidades,
    logs_guardados: Vec<LinhaLog>,
    tabela: TabelaSrv,
    artefato: Option<Artefato>,
}

impl BurburinhoDriver {
    /// Driver com CA própria: o caso da suíte de contrato
    /// e da rodada c2s.
    pub fn novo() -> BurburinhoDriver {
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        BurburinhoDriver {
            fonte: FonteCa::Propria(Box::new(CaBancada::nova())),
            estado: Estado::NaoProvisionada,
            caps: Capacidades::default(),
            logs_guardados: Vec::new(),
            tabela: Arc::new(Mutex::new(Tabela::default())),
            artefato: None,
        }
    }

    /// Driver dividindo a CA da `Rede` do peer: o caso da
    /// rodada s2s.
    pub fn da_rede(rede: &Arc<Rede>) -> BurburinhoDriver {
        BurburinhoDriver {
            fonte: FonteCa::DaRede(rede.clone()),
            estado: Estado::NaoProvisionada,
            caps: Capacidades::default(),
            logs_guardados: Vec::new(),
            tabela: Arc::new(Mutex::new(Tabela::default())),
            artefato: None,
        }
    }

    /// O DER da CA que emite a folha desta instância — a
    /// raiz que o agente validador recebe na
    /// `ConfigConexao`.
    pub fn ca_der(&self) -> Vec<u8> {
        self.fonte.der()
    }

    /// O commit da fonte do qual o binário sob teste foi
    /// construído, registrado no provisionamento.
    pub fn commit_sob_teste(&self) -> Option<&str> {
        self.artefato.as_ref().map(|a| a.commit.as_str())
    }

    /// O SHA-256 do binário sob teste.
    pub fn hash_binario(&self) -> Option<&str> {
        self.artefato.as_ref().map(|a| a.sha256.as_str())
    }

    /// Registra na tabela do DNS de bancada os SRV de um
    /// domínio remoto da rodada: é assim que a via de
    /// saída do Burburinho encontra o peer (e o
    /// verificador de dialback encontra o autoritativo).
    pub fn registrar_srv(
        &self,
        dominio_remoto: &str,
        alvo: &str,
        porta_starttls: u16,
        porta_direta: u16,
    ) {
        let mut t = self.tabela.lock().unwrap();
        t.srv.insert(
            format!("_xmpp-server._tcp.{dominio_remoto}"),
            vec![(alvo.to_string(), porta_starttls)],
        );
        t.srv.insert(
            format!("_xmpps-server._tcp.{dominio_remoto}"),
            vec![(alvo.to_string(), porta_direta)],
        );
        t.a.insert(dominio_remoto.to_string());
        t.a.insert(alvo.to_string());
    }
}

impl Default for BurburinhoDriver {
    fn default() -> Self {
        Self::novo()
    }
}

/// PEM a partir do DER, com o rótulo do tipo.
fn pem(rotulo: &str, der: &[u8]) -> String {
    use base64::Engine;
    let b64 = base64::engine::general_purpose::STANDARD.encode(der);
    let mut s = format!("-----BEGIN {rotulo}-----\n");
    for linha in b64.as_bytes().chunks(64) {
        s.push_str(std::str::from_utf8(linha).expect("base64 é ascii"));
        s.push('\n');
    }
    s.push_str(&format!("-----END {rotulo}-----\n"));
    s
}

fn porta_livre() -> Result<u16, ErroDriver> {
    let l = TcpListener::bind("127.0.0.1:0")
        .map_err(|e| ErroDriver::Provisionamento(format!("sortear porta: {e}")))?;
    Ok(l.local_addr()
        .map_err(|e| ErroDriver::Provisionamento(format!("porta sorteada: {e}")))?
        .port())
}

fn ler_logs_do_arquivo(log: &Path) -> Vec<LinhaLog> {
    let Ok(texto) = fs::read_to_string(log) else {
        return Vec::new();
    };
    texto
        .lines()
        .enumerate()
        .map(|(i, l)| LinhaLog {
            instante: (i + 1) as u64,
            texto: l.to_string(),
        })
        .collect()
}

fn rabo_do_log(log: &Path) -> String {
    let linhas = ler_logs_do_arquivo(log);
    linhas
        .iter()
        .rev()
        .take(5)
        .map(|l| l.texto.as_str())
        .collect::<Vec<_>>()
        .join(" | ")
}

impl Driver for BurburinhoDriver {
    fn provisionar(&mut self, pedido: &Pedido) -> Result<(), ErroDriver> {
        if !matches!(self.estado, Estado::NaoProvisionada) {
            return Err(ErroDriver::Provisionamento(
                "instância já provisionada ou desmontada".to_string(),
            ));
        }
        if !pedido.dominio.ends_with(".test") {
            return Err(ErroDriver::Provisionamento(format!(
                "domínio fora de .test: {}",
                pedido.dominio
            )));
        }
        // O artefato é um commit: prepara (ou reaproveita
        // do cache) antes de qualquer efeito na instância.
        let artefato = preparar_artefato()?;
        self.artefato = Some(artefato);

        let n = CONTADOR.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("e2e-burburinho-{}-{n}", std::process::id()));
        let resultado = self.subir_instancia(&dir, pedido);
        if let Err(e) = resultado {
            let _ = fs::remove_dir_all(&dir);
            return Err(e);
        }
        Ok(())
    }

    fn criar_conta(&mut self, usuario: &str, senha: &str) -> Result<(), ErroDriver> {
        let (binario, config, dominio) = match &self.estado {
            Estado::Provisionada(i) => {
                if i.contas.contains(usuario) {
                    return Err(ErroDriver::Conta(format!(
                        "conta já existe: {usuario}@{}",
                        i.dominio
                    )));
                }
                let binario = self
                    .artefato
                    .as_ref()
                    .map(|a| a.binario.clone())
                    .ok_or_else(|| ErroDriver::Conta("artefato não preparado".to_string()))?;
                (binario, i.config.clone(), i.dominio.clone())
            }
            _ => {
                return Err(ErroDriver::Conta("instância não provisionada".to_string()));
            }
        };
        criar_conta_cli(&binario, &config, usuario, &dominio, senha)?;
        if let Estado::Provisionada(i) = &mut self.estado {
            i.contas.insert(usuario.to_string());
        }
        Ok(())
    }

    fn enderecos(&self) -> Result<Enderecos, ErroDriver> {
        match &self.estado {
            Estado::Provisionada(i) => Ok(i.enderecos.clone()),
            _ => Err(ErroDriver::Endereco(
                "instância não provisionada".to_string(),
            )),
        }
    }

    fn ler_disco(&mut self) -> Result<AnuncioDisco, ErroDriver> {
        // Pela porta de Direct TLS, de propósito: a
        // subida STARTTLS da 5222 do Burburinho tem o
        // defeito de corrida do burburinho#65 (o handshake
        // herda o teto de leitura de 100 ms da fase em
        // claro e morre com EAGAIN sob carga). O disco é
        // leitura de bancada; quem mede o defeito, com
        // tentativas registradas, é o passo C1 da rodada
        // c2s — não esta consulta.
        let (porta, dominio, senha, ca_der) = match &self.estado {
            Estado::Provisionada(i) => (
                i.enderecos.c2s_direct_tls.ok_or_else(|| {
                    ErroDriver::Disco("sem porta c2s direta na instância".to_string())
                })?,
                i.dominio.clone(),
                i.senha_servico.clone(),
                self.fonte.der(),
            ),
            _ => return Err(ErroDriver::Disco("instância não provisionada".to_string())),
        };
        consultar_disco_tls_direto(porta, &dominio, &senha, &ca_der).map_err(ErroDriver::Disco)
    }

    fn coletar_logs(&self) -> Result<Vec<LinhaLog>, ErroDriver> {
        match &self.estado {
            Estado::Provisionada(i) => Ok(ler_logs_do_arquivo(&i.log)),
            Estado::Desmontada => Ok(self.logs_guardados.clone()),
            Estado::NaoProvisionada => Ok(Vec::new()),
        }
    }

    fn desmontar(&mut self) -> Result<ProvaDesmontagem, ErroDriver> {
        let mut inst = match std::mem::replace(&mut self.estado, Estado::Desmontada) {
            Estado::Provisionada(i) => i,
            outro => {
                self.estado = outro;
                return Err(ErroDriver::Desmontagem(
                    "instância não provisionada".to_string(),
                ));
            }
        };
        self.logs_guardados = ler_logs_do_arquivo(&inst.log);
        let pid = inst.processo.id();
        // SIGTERM primeiro, com prazo curto; SIGKILL se o
        // processo ficar. O namespace de montagem morre
        // com ele.
        let _ = Command::new("kill").arg(pid.to_string()).output();
        let limite = Instant::now() + Duration::from_secs(3);
        while Path::new(&format!("/proc/{pid}")).exists() && Instant::now() < limite {
            std::thread::sleep(Duration::from_millis(50));
        }
        if Path::new(&format!("/proc/{pid}")).exists() {
            let _ = inst.processo.kill();
        }
        let _ = inst.processo.wait();
        inst.dns.parar();
        let processo_ausente = !Path::new(&format!("/proc/{pid}")).exists();
        let portas = [
            inst.enderecos.c2s_starttls,
            inst.enderecos.c2s_direct_tls,
            inst.enderecos.s2s_starttls,
            inst.enderecos.s2s_direct_tls,
        ];
        let portas_livres = portas
            .iter()
            .flatten()
            .all(|p| TcpStream::connect(("127.0.0.1", *p)).is_err());
        let _ = fs::remove_dir_all(&inst.dir);
        let diretorio_removido = !inst.dir.exists();
        Ok(ProvaDesmontagem {
            processo_ausente,
            portas_livres,
            diretorio_removido,
        })
    }

    fn capacidades(&self) -> &Capacidades {
        &self.caps
    }
}

/// Cria a conta pela via nativa do servidor sob teste:
/// `burburinho --config <cfg> user add <jid>`, com a
/// senha na primeira linha do stdin. A escrita é no
/// SQLite da instância, que o servidor em execução
/// também abre: uma recusa transitória por trava de
/// banco tenta de novo algumas vezes antes de virar
/// erro nomeado.
fn criar_conta_cli(
    binario: &Path,
    config: &Path,
    usuario: &str,
    dominio: &str,
    senha: &str,
) -> Result<(), ErroDriver> {
    if binario.as_os_str().is_empty() {
        return Err(ErroDriver::Conta("artefato não preparado".to_string()));
    }
    let jid = format!("{usuario}@{dominio}");
    let mut ultimo = String::new();
    for tentativa in 0..5 {
        if tentativa > 0 {
            std::thread::sleep(Duration::from_millis(300));
        }
        let mut filho = Command::new(binario)
            .arg("--config")
            .arg(config)
            .args(["user", "add", &jid])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| ErroDriver::Conta(format!("user add: {e}")))?;
        if let Some(mut stdin) = filho.stdin.take() {
            use std::io::Write;
            let _ = stdin.write_all(format!("{senha}\n").as_bytes());
        }
        let saida = filho
            .wait_with_output()
            .map_err(|e| ErroDriver::Conta(format!("user add: {e}")))?;
        if saida.status.success() {
            return Ok(());
        }
        ultimo = format!(
            "user add {jid} saiu {}: {}",
            saida.status,
            String::from_utf8_lossy(&saida.stderr).trim()
        );
        if !ultimo.contains("locked") && !ultimo.contains("busy") {
            break;
        }
    }
    Err(ErroDriver::Conta(ultimo))
}

impl BurburinhoDriver {
    fn subir_instancia(&mut self, dir: &Path, pedido: &Pedido) -> Result<(), ErroDriver> {
        let artefato = self
            .artefato
            .as_ref()
            .ok_or_else(|| ErroDriver::Provisionamento("artefato não preparado".to_string()))?;
        let data = dir.join("data");
        let certs = dir.join("certs");
        fs::create_dir_all(&data)
            .and_then(|_| fs::create_dir_all(&certs))
            .map_err(|e| ErroDriver::Provisionamento(format!("criar diretório: {e}")))?;

        let (cadeia, chave) = self.fonte.folha(&pedido.dominio, pedido.cenario);
        let mut cert_pem = String::new();
        for c in &cadeia {
            cert_pem.push_str(&pem("CERTIFICATE", c.as_ref()));
        }
        let cert_path = certs.join(format!("{}.crt", pedido.dominio));
        let key_path = certs.join(format!("{}.key", pedido.dominio));
        let ca_path = certs.join("ca.crt");
        let ca_der = if pedido.cenario == CenarioCertificado::Autoassinado {
            cadeia[0].as_ref().to_vec()
        } else {
            self.fonte.der()
        };
        fs::write(&cert_path, &cert_pem)
            .and_then(|_| fs::write(&key_path, pem("PRIVATE KEY", chave.secret_der())))
            .and_then(|_| fs::write(&ca_path, pem("CERTIFICATE", &ca_der)))
            .map_err(|e| ErroDriver::Provisionamento(format!("certificados: {e}")))?;

        let mut portas = HashSet::new();
        while portas.len() < 4 {
            portas.insert(porta_livre()?);
        }
        let mut it = portas.into_iter();
        let (p_c2s, p_c2s_tls, p_s2s, p_s2s_tls) = (
            it.next().unwrap(),
            it.next().unwrap(),
            it.next().unwrap(),
            it.next().unwrap(),
        );

        let config = dir.join("burburinho.toml");
        let texto = format!(
            "data_dir = \"{}\"\nc2s_port = {p_c2s}\nc2s_tls_port = {p_c2s_tls}\ns2s_port = {p_s2s}\ns2s_tls_port = {p_s2s_tls}\n\n[[vhost]]\ndomain = \"{}\"\ncert = \"{}\"\nkey = \"{}\"\nfederation = true\n",
            data.display(),
            pedido.dominio,
            cert_path.display(),
            key_path.display(),
        );
        fs::write(&config, texto)
            .map_err(|e| ErroDriver::Provisionamento(format!("config: {e}")))?;

        // O resolv.conf da bancada: só o nameserver da
        // bancada. É ele que o processo enxerga, pelo
        // bind dentro do namespace dele.
        let resolv = dir.join("resolv.conf");
        fs::write(&resolv, "nameserver 127.0.0.1\n")
            .map_err(|e| ErroDriver::Provisionamento(format!("resolv.conf: {e}")))?;

        // O domínio da instância resolve pra bancada desde
        // o nascimento (o A dele mesmo); os remotos entram
        // por registrar_srv.
        {
            let mut t = self.tabela.lock().unwrap();
            t.a.insert(pedido.dominio.clone());
        }
        let mut dns = DnsBancada::iniciar(self.tabela.clone())?;

        let log_path = dir.join("burburinho.log");
        let log_file = fs::File::create(&log_path)
            .map_err(|e| ErroDriver::Provisionamento(format!("log: {e}")))?;
        let log_err = log_file
            .try_clone()
            .map_err(|e| ErroDriver::Provisionamento(format!("log: {e}")))?;

        // O processo sobe no namespace de montagem dele:
        // bind do resolv.conf da bancada e exec do serve,
        // com a CA da bancada como loja do sistema via
        // SSL_CERT_FILE (a loja dele é a do SO, carregada
        // pelo rustls-native-certs, que honra a variável).
        let script = format!(
            "mount --bind '{}' /etc/resolv.conf && exec '{}' --config '{}' serve",
            resolv.display(),
            artefato.binario.display(),
            config.display(),
        );
        let processo = Command::new("unshare")
            .args(["-m", "sh", "-c", &script])
            .env("SSL_CERT_FILE", &ca_path)
            .stdout(Stdio::from(log_file))
            .stderr(Stdio::from(log_err))
            .spawn();
        let mut processo = match processo {
            Ok(p) => p,
            Err(e) => {
                dns.parar();
                return Err(ErroDriver::Provisionamento(format!(
                    "subir o processo: {e}"
                )));
            }
        };

        // As quatro portas provam a subida.
        let limite = Instant::now() + Duration::from_secs(20);
        for p in [p_c2s, p_c2s_tls, p_s2s, p_s2s_tls] {
            loop {
                if TcpStream::connect(("127.0.0.1", p)).is_ok() {
                    break;
                }
                if let Ok(Some(status)) = processo.try_wait() {
                    dns.parar();
                    return Err(ErroDriver::PortaNaoAbriu(format!(
                        "processo saiu {status} antes da porta {p}; log: {}",
                        rabo_do_log(&log_path)
                    )));
                }
                if Instant::now() > limite {
                    let _ = processo.kill();
                    dns.parar();
                    return Err(ErroDriver::PortaNaoAbriu(format!(
                        "porta {p} não abriu; log: {}",
                        rabo_do_log(&log_path)
                    )));
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }

        let senha_servico = format!(
            "bancada-{}-{}",
            std::process::id(),
            CONTADOR.load(Ordering::SeqCst)
        );
        if let Err(e) = criar_conta_cli(
            &artefato.binario,
            &config,
            USUARIO_SERVICO,
            &pedido.dominio,
            &senha_servico,
        ) {
            let _ = processo.kill();
            dns.parar();
            return Err(match e {
                ErroDriver::Conta(m) => ErroDriver::Provisionamento(m),
                outro => outro,
            });
        }

        let mut contas = HashSet::new();
        contas.insert(USUARIO_SERVICO.to_string());
        self.caps = pedido.capacidades.clone();
        self.estado = Estado::Provisionada(Box::new(Instancia {
            dir: dir.to_path_buf(),
            config,
            log: log_path,
            dominio: pedido.dominio.clone(),
            enderecos: Enderecos {
                host: "127.0.0.1".to_string(),
                c2s_starttls: Some(p_c2s),
                c2s_direct_tls: Some(p_c2s_tls),
                s2s_starttls: Some(p_s2s),
                s2s_direct_tls: Some(p_s2s_tls),
            },
            senha_servico,
            contas,
            processo,
            dns,
        }));
        Ok(())
    }
}
