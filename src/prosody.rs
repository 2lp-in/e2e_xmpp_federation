//! O driver do Prosody (ticket #6): o harness descartável
//! do servidor real pinado, implementando o contrato do
//! ticket #5. O desenho mora em `docs/prosody.md`.
//!
//! A instância é um processo `prosody` por provisionamento,
//! com diretório, config, dados, certificados e log próprios
//! sob o temporário do sistema — o binário executado é o da
//! instalação persistente do artefato pinado na home.

use std::collections::HashSet;
use std::fs;
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use rustls::pki_types::{CertificateDer, PrivateKeyDer};

use crate::agente::conexao::{self, Conexao};
use crate::agente::scram::ScramCliente;
use crate::agente::stanza::EventoXml;
use crate::dns::TabelaDns;
use crate::driver::{
    AnuncioDisco, Capacidades, CenarioCertificado, Driver, Enderecos, ErroDriver, LinhaLog, Pedido,
    ProvaDesmontagem,
};
use crate::peer::Rede;
use crate::peer::VarianteCert;
use crate::peer::cert::{CaBancada, folha_autoassinada};

/// A versão pinada do artefato (pacote Ubuntu 24.04). O
/// provisionar confere a instalação contra esta constante:
/// a bancada roda o que está registrado, não o que a
/// máquina tiver um dia.
pub const VERSAO_PROSODY: &str = "0.12.4-1build3";

/// A instalação persistente do artefato pinado: a árvore
/// extraída do pacote mora na home
/// (`~/.local/prosody-<versão>/`), fora do alcance da
/// restauração de pacotes do sistema — que removeu o
/// pacote duas vezes e parou os tickets #6 e #23. O
/// procedimento reproduzível é
/// `scripts/instalar-prosody-persistente.sh`; a variável
/// `E2E_PROSODY_HOME` troca a raiz da árvore quando
/// apontada.
fn base_prosody() -> PathBuf {
    if let Some(dir) = std::env::var_os("E2E_PROSODY_HOME") {
        return PathBuf::from(dir);
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    home.join(".local")
        .join(format!("prosody-{VERSAO_PROSODY}"))
}

/// O `prosodyctl` da instalação persistente: o wrapper em
/// `~/.local/bin` que roda o lançador da árvore com o Lua
/// e os módulos da própria árvore.
fn ctl_bin() -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    home.join(".local").join("bin").join("prosodyctl")
}

/// A versão do artefato como o instalador a registrou: o
/// marcador `VERSAO-PACOTE` da árvore, gravado dos
/// metadados do próprio `.deb` na instalação.
fn versao_instalada() -> Result<String, ErroDriver> {
    let marcador = base_prosody().join("VERSAO-PACOTE");
    fs::read_to_string(&marcador)
        .map(|t| t.trim().to_string())
        .map_err(|e| {
            ErroDriver::Provisionamento(format!(
                "instalação persistente do prosody não encontrada ({}): {e}; \
                 rode scripts/instalar-prosody-persistente.sh",
                marcador.display()
            ))
        })
}
const USUARIO_SERVICO: &str = "bancada";

static CONTADOR: AtomicU64 = AtomicU64::new(0);

/// De onde vem a CA que emite a folha do Prosody: própria
/// do driver, ou a `Rede` do peer — a segunda forma é a que
/// deixa a rodada s2s federar por EXTERNAL com uma âncora
/// só pros dois lados.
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
    ) -> (Vec<CertificateDer<'static>>, PrivateKeyDer<'static>) {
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

struct Instancia {
    dir: PathBuf,
    config: PathBuf,
    log: PathBuf,
    pidfile: PathBuf,
    dominio: String,
    enderecos: Enderecos,
    senha_servico: String,
    contas: HashSet<String>,
}

enum Estado {
    NaoProvisionada,
    Provisionada(Box<Instancia>),
    Desmontada,
}

pub struct ProsodyDriver {
    fonte: FonteCa,
    estado: Estado,
    caps: Capacidades,
    logs_guardados: Vec<LinhaLog>,
    /// O modo DNS da federação SUT×SUT (#11): a tabela
    /// compartilhada da rodada (onde a instância
    /// registra o próprio SRV) e o domínio remoto que
    /// ela precisa encontrar.
    dns: Option<ModoDns>,
}

/// O que o modo DNS carrega: a tabela da rodada e o
/// domínio do outro SUT.
struct ModoDns {
    tabela: TabelaDns,
    remoto: String,
}

impl ProsodyDriver {
    /// Driver com CA própria: o caso da suíte de contrato e
    /// da rodada c2s.
    pub fn novo() -> ProsodyDriver {
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        ProsodyDriver {
            fonte: FonteCa::Propria(Box::new(CaBancada::nova())),
            estado: Estado::NaoProvisionada,
            caps: Capacidades::default(),
            logs_guardados: Vec::new(),
            dns: None,
        }
    }

    /// Driver dividindo a CA da `Rede` do peer: o caso da
    /// rodada s2s.
    pub fn da_rede(rede: &Arc<Rede>) -> ProsodyDriver {
        ProsodyDriver {
            fonte: FonteCa::DaRede(rede.clone()),
            estado: Estado::NaoProvisionada,
            caps: Capacidades::default(),
            logs_guardados: Vec::new(),
            dns: None,
        }
    }

    /// Driver da federação SUT×SUT (#11): CA da `Rede`
    /// da rodada, a tabela DNS compartilhada dela e o
    /// domínio do outro SUT — que tem que provisionar
    /// ANTES (é do SRV dele na tabela que a config de
    /// DNS desta instância nasce).
    pub fn da_rede_com_dns(rede: &Arc<Rede>, tabela: TabelaDns, remoto: &str) -> ProsodyDriver {
        ProsodyDriver {
            fonte: FonteCa::DaRede(rede.clone()),
            estado: Estado::NaoProvisionada,
            caps: Capacidades::default(),
            logs_guardados: Vec::new(),
            dns: Some(ModoDns {
                tabela,
                remoto: remoto.to_string(),
            }),
        }
    }

    /// O DER da CA que emite a folha desta instância — a
    /// raiz que o agente validador recebe na `ConfigConexao`.
    pub fn ca_der(&self) -> Vec<u8> {
        self.fonte.der()
    }
}

impl Default for ProsodyDriver {
    fn default() -> Self {
        Self::novo()
    }
}

/// PEM a partir do DER, com o rótulo do tipo — o Prosody lê
/// os arquivos da instância nesse formato.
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

/// O prazo da bancada pra qualquer chamada ao
/// `prosodyctl`. Quem decide quanto a subida pode
/// demorar é a bancada, não a ferramenta: no ticket #21
/// o `prosodyctl start` ficou em espera eterna por um
/// daemon que nunca daemonizou, e o driver, esperando o
/// processo sem prazo, nunca voltou.
const PRAZO_CTL: Duration = Duration::from_secs(60);

fn ctl(config: &Path, args: &[&str]) -> Result<String, String> {
    use std::io::Read;

    let mut filho = Command::new(ctl_bin())
        .arg("--config")
        .arg(config)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("prosodyctl {args:?}: {e}"))?;

    // Leitores dedicados drenam os dois pipes desde o
    // nascimento do processo: a espera é pelo processo
    // do `prosodyctl`, nunca pelo EOF dos pipes — um
    // daemon que não daemoniza os segura abertos, e foi
    // assim que a subida travou (ticket #21).
    let (tx, rx) = std::sync::mpsc::channel::<Vec<u8>>();
    let canos: [Option<Box<dyn Read + Send>>; 2] = [
        filho
            .stdout
            .take()
            .map(|c| Box::new(c) as Box<dyn Read + Send>),
        filho
            .stderr
            .take()
            .map(|c| Box::new(c) as Box<dyn Read + Send>),
    ];
    for cano in canos.into_iter().flatten() {
        let tx = tx.clone();
        let mut cano = cano;
        std::thread::spawn(move || {
            let mut v = Vec::new();
            let _ = cano.read_to_end(&mut v);
            let _ = tx.send(v);
        });
    }
    drop(tx);

    let limite = Instant::now() + PRAZO_CTL;
    let status = loop {
        match filho.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if Instant::now() < limite => {
                std::thread::sleep(Duration::from_millis(50));
            }
            Ok(None) => {
                let _ = filho.kill();
                let _ = filho.wait();
                return Err(format!(
                    "prosodyctl {args:?} excedeu o prazo de {}s da bancada e foi encerrado",
                    PRAZO_CTL.as_secs()
                ));
            }
            Err(e) => return Err(format!("prosodyctl {args:?}: {e}")),
        }
    };

    // O processo encerrou e os pipes fecham com ele; a
    // coleta tem uma graça curta pra um neto
    // retardatário não segurar a bancada.
    let mut texto = String::new();
    for _ in 0..2 {
        match rx.recv_timeout(Duration::from_secs(2)) {
            Ok(v) => texto.push_str(&String::from_utf8_lossy(&v)),
            Err(_) => break,
        }
    }
    if status.success() {
        Ok(texto)
    } else {
        Err(format!(
            "prosodyctl {args:?} saiu {status}: {}",
            texto.trim()
        ))
    }
}

fn liberar_permissoes(dir: &Path) -> Result<(), ErroDriver> {
    // O daemon desce pra usuária `prosody` ao subir como
    // root; a árvore da instância precisa ser atravessável
    // e gravável por ela. É diretório temporário de bancada,
    // apagado na desmontagem.
    let meta =
        fs::metadata(dir).map_err(|e| ErroDriver::Provisionamento(format!("permissoes: {e}")))?;
    let modo = if meta.is_dir() { 0o777 } else { 0o666 };
    fs::set_permissions(dir, fs::Permissions::from_mode(modo))
        .map_err(|e| ErroDriver::Provisionamento(format!("permissoes: {e}")))?;
    if meta.is_dir() {
        for entrada in fs::read_dir(dir)
            .map_err(|e| ErroDriver::Provisionamento(format!("permissoes: {e}")))?
        {
            let entrada =
                entrada.map_err(|e| ErroDriver::Provisionamento(format!("permissoes: {e}")))?;
            liberar_permissoes(&entrada.path())?;
        }
    }
    Ok(())
}

/// Garante travessia (o+x) nos ancestrais do diretório da
/// instância: se o temporário do sistema mora sob um
/// diretório privado (ex.: TMPDIR apontando pra dentro da
/// home), a usuária `prosody` não alcança a config e o
/// daemon nem lê o arquivo — achado da linha de base da
/// mutação do #6. Só acrescenta o bit de travessia; nunca
/// remove permissão de ninguém.
fn liberar_travessia(dir: &Path) -> Result<(), ErroDriver> {
    let mut atual = dir.parent();
    while let Some(p) = atual {
        if let Ok(meta) = fs::metadata(p) {
            let modo = meta.permissions().mode();
            if modo & 0o001 == 0 {
                let _ = fs::set_permissions(p, fs::Permissions::from_mode(modo | 0o001));
            }
        }
        atual = p.parent();
    }
    Ok(())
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

impl Driver for ProsodyDriver {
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
        // O artefato pinado é conferido, não presumido:
        // a versão registrada na instalação persistente
        // da home, lida do marcador gravado dos metadados
        // do próprio pacote.
        let versao = versao_instalada()?;
        if versao != VERSAO_PROSODY {
            return Err(ErroDriver::Provisionamento(format!(
                "prosody instalado é {versao:?}, o pinado é {VERSAO_PROSODY}"
            )));
        }

        let n = CONTADOR.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("e2e-prosody-{}-{n}", std::process::id()));
        let resultado = self.subir_instancia(&dir, pedido);
        if let Err(e) = resultado {
            // Provisionamento que falhou não deixa instância
            // pela metade: para o processo se subiu e apaga
            // a árvore.
            let config = dir.join("prosody.cfg.lua");
            if config.exists() {
                let _ = ctl(&config, &["stop"]);
            }
            let _ = fs::remove_dir_all(&dir);
            return Err(e);
        }
        Ok(())
    }

    fn criar_conta(&mut self, usuario: &str, senha: &str) -> Result<(), ErroDriver> {
        let inst = match &mut self.estado {
            Estado::Provisionada(i) => i,
            _ => {
                return Err(ErroDriver::Conta("instância não provisionada".to_string()));
            }
        };
        if inst.contas.contains(usuario) {
            return Err(ErroDriver::Conta(format!(
                "conta já existe: {usuario}@{}",
                inst.dominio
            )));
        }
        let dominio = inst.dominio.clone();
        ctl(&inst.config, &["register", usuario, &dominio, senha]).map_err(ErroDriver::Conta)?;
        inst.contas.insert(usuario.to_string());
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
        let (porta, dominio, senha, ca_der) = match &self.estado {
            Estado::Provisionada(i) => (
                i.enderecos
                    .c2s_starttls
                    .ok_or_else(|| ErroDriver::Disco("sem porta c2s na instância".to_string()))?,
                i.dominio.clone(),
                i.senha_servico.clone(),
                self.fonte.der(),
            ),
            _ => return Err(ErroDriver::Disco("instância não provisionada".to_string())),
        };
        consultar_disco(porta, &dominio, &senha, &ca_der).map_err(ErroDriver::Disco)
    }

    fn coletar_logs(&self) -> Result<Vec<LinhaLog>, ErroDriver> {
        match &self.estado {
            Estado::Provisionada(i) => Ok(ler_logs_do_arquivo(&i.log)),
            Estado::Desmontada => Ok(self.logs_guardados.clone()),
            Estado::NaoProvisionada => Ok(Vec::new()),
        }
    }

    fn desmontar(&mut self) -> Result<ProvaDesmontagem, ErroDriver> {
        let inst = match std::mem::replace(&mut self.estado, Estado::Desmontada) {
            Estado::Provisionada(i) => i,
            outro => {
                self.estado = outro;
                return Err(ErroDriver::Desmontagem(
                    "instância não provisionada".to_string(),
                ));
            }
        };
        self.logs_guardados = ler_logs_do_arquivo(&inst.log);
        let pid = fs::read_to_string(&inst.pidfile)
            .ok()
            .and_then(|t| t.trim().parse::<i32>().ok());
        let _ = ctl(&inst.config, &["stop"]);
        if let Some(pid) = pid {
            let limite = Instant::now() + Duration::from_secs(5);
            while Path::new(&format!("/proc/{pid}")).exists() && Instant::now() < limite {
                std::thread::sleep(Duration::from_millis(50));
            }
            if Path::new(&format!("/proc/{pid}")).exists() {
                let _ = Command::new("kill").arg(pid.to_string()).output();
                std::thread::sleep(Duration::from_millis(200));
            }
        }
        let processo_ausente = pid
            .map(|p| !Path::new(&format!("/proc/{p}")).exists())
            .unwrap_or(true);
        let portas = [
            inst.enderecos.c2s_starttls,
            inst.enderecos.c2s_direct_tls,
            inst.enderecos.s2s_starttls,
            inst.enderecos.s2s_direct_tls,
            inst.enderecos.c2s_websocket,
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

impl ProsodyDriver {
    fn subir_instancia(&mut self, dir: &Path, pedido: &Pedido) -> Result<(), ErroDriver> {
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
        fs::write(&cert_path, &cert_pem)
            .and_then(|_| fs::write(&key_path, pem("PRIVATE KEY", chave.secret_der())))
            .and_then(|_| {
                let ca_der = if pedido.cenario == CenarioCertificado::Autoassinado {
                    cadeia[0].as_ref().to_vec()
                } else {
                    self.fonte.der()
                };
                fs::write(&ca_path, pem("CERTIFICATE", &ca_der))
            })
            .map_err(|e| ErroDriver::Provisionamento(format!("certificados: {e}")))?;

        // Com a capacidade `websocket` declarada, uma
        // quarta porta sobe: a do WebSocket c2s sobre
        // TLS (ticket #12) — a via dos clientes que só
        // falam WebSocket, como o Cochicho.
        let quer_ws = pedido.capacidades.websocket;
        let mut portas = HashSet::new();
        while portas.len() < if quer_ws { 4 } else { 3 } {
            portas.insert(porta_livre()?);
        }
        let mut it = portas.into_iter();
        let (p_c2s, p_direta, p_s2s) = (it.next().unwrap(), it.next().unwrap(), it.next().unwrap());
        let p_ws = if quer_ws {
            Some(it.next().unwrap())
        } else {
            None
        };

        // No modo DNS da federação (#11), a instância
        // se anuncia na tabela da rodada: só o
        // `_xmpp-server` — o 0.12 não tem s2s em TLS
        // direto, e registrar a porta errada faria o par
        // tentar o protocolo errado.
        if let Some(m) = &self.dns {
            m.tabela
                .registrar_srv(&pedido.dominio, &pedido.dominio, p_s2s, None);
        }

        // E o DNS do próprio daemon, no mesmo modo: o
        // libunbound do Prosody sintetiza NXDOMAIN local
        // pros TLDs de uso especial (.test!) antes de
        // qualquer consulta — medido na execução do #11
        // com o lunbound isolado: nem o resolv.conf da
        // bancada nem forward explícito mudam isso; o
        // que passa é `local-data` (que vence a zona
        // embutida pelo casamento mais longo) pro SRV do
        // remoto, com o A do alvo vindo do arquivo de
        // hosts da bancada (hoststxt). O SRV do remoto
        // tem que já estar na tabela — o outro SUT
        // provisiona antes; sem ele, é erro de
        // provisionamento, sem fallback silencioso.
        let mut secao_unbound = String::new();
        if let Some(m) = &self.dns {
            // O `local-data` tem UM slot por chave nas
            // opções do lunbound — e o slot vai pro
            // `_xmpps-server` (TLS direto), não pro
            // `_xmpp-server`: medido no código do
            // Prosody 0.12 (net/server_epoll.lua +
            // mod_s2s.lua), a saída s2s por STARTTLS não
            // manda SNI — só a de TLS direto manda
            // (servername = domínio remoto). Sem SNI, o
            // Burburinho não resolve o certificado dele
            // (não há certificado padrão, por desenho) e
            // o handshake morre com "no server
            // certificate chain resolved". Com o SRV de
            // TLS direto no local-data, a cadeia de
            // resolução do Prosody prefere essa via e a
            // federação anda por ela (XEP-0368). Sem SRV
            // direto registrado, cai pro `_xmpp-server` —
            // e aí o remoto precisa aceitar conexão sem
            // SNI, o que fica visível no placar.
            let (rotulo_srv, alvo, porta_remota) = match m.tabela.srv_direto_de(&m.remoto) {
                Some((alvo, porta)) => ("_xmpps-server", alvo, porta),
                None => {
                    let (alvo, porta) = m.tabela.srv_de(&m.remoto).ok_or_else(|| {
                        ErroDriver::Provisionamento(format!(
                            "sem SRV de {} na tabela da rodada (o outro SUT provisiona antes)",
                            m.remoto
                        ))
                    })?;
                    ("_xmpp-server", alvo, porta)
                }
            };
            let hosts = dir.join("hosts-bancada");
            fs::write(&hosts, format!("127.0.0.1 {alvo}\n"))
                .map_err(|e| ErroDriver::Provisionamento(format!("hosts da bancada: {e}")))?;
            secao_unbound = format!(
                "unbound = {{ hoststxt = \"{}\", options = {{ [\"local-data:\"] = \"{}._tcp.{}. 60 IN SRV 0 5 {} {}.\" }} }}\n",
                hosts.display(),
                rotulo_srv,
                m.remoto,
                porta_remota,
                alvo,
            );
        }

        // A seção WebSocket: o `mod_websocket` monta
        // sobre o servidor http do Prosody; a via
        // segura é a porta https com o certificado da
        // própria instância, e o caminho é o da RFC
        // 7395 (`/xmpp-websocket`).
        let secao_ws = match p_ws {
            Some(p) => format!(
                "https_ports = {{ {p} }}\nhttps_ssl = {{ key = \"{}\", certificate = \"{}\" }}\n",
                key_path.display(),
                cert_path.display()
            ),
            None => String::new(),
        };
        let modulos_ws = if p_ws.is_some() {
            ", \"websocket\""
        } else {
            ""
        };

        let dir_s = dir.display();
        let config = dir.join("prosody.cfg.lua");
        // `run_as_root = true`: a bancada roda como root
        // nesta VM e as instâncias são descartáveis, em
        // loopback, numa máquina selada. Sem a opção, o
        // `mod_posix` do Prosody pinado recusa root no
        // meio da carga e a recusa quebra no shutdown —
        // a subida fica pela metade, sem daemonizar e
        // sem pidfile (ticket #21). A trava é de
        // produção; aqui ela não é propriedade sob teste.
        let texto = format!(
            "data_path = \"{dir_s}/data\"\n\
             pidfile = \"{dir_s}/prosody.pid\"\n\
             run_as_root = true\n\
             log = {{ {{ levels = {{ min = \"info\" }}, to = \"file\", filename = \"{dir_s}/prosody.log\" }} }}\n\
             c2s_ports = {{ {p_c2s} }}\n\
             legacy_ssl_ports = {{ {p_direta} }}\n\
             legacy_ssl_ssl = {{ key = \"{key}\", certificate = \"{cert}\" }}\n\
             s2s_ports = {{ {p_s2s} }}\n\
             ssl = {{ cafile = \"{ca}\" }}\n\
             {ws}\
             {unbound}\
             modules_enabled = {{ \"roster\", \"saslauth\", \"tls\", \"dialback\", \"disco\", \"carbons\", \"mam\", \"smacks\", \"ping\"{modulos_ws} }}\n\
             s2s_require_encryption = true\n\
             s2s_secure_auth = true\n\
             VirtualHost \"{dom}\"\n\
             \x20 authentication = \"internal_hashed\"\n\
             \x20 password_hash = \"SHA-256\"\n\
             \x20 ssl = {{ key = \"{key}\", certificate = \"{cert}\", cafile = \"{ca}\" }}\n",
            dir_s = dir_s,
            key = key_path.display(),
            cert = cert_path.display(),
            ca = ca_path.display(),
            dom = pedido.dominio,
            unbound = secao_unbound,
            ws = secao_ws,
            modulos_ws = modulos_ws,
        );
        fs::write(&config, texto)
            .map_err(|e| ErroDriver::Provisionamento(format!("config: {e}")))?;
        liberar_permissoes(dir)?;
        liberar_travessia(dir)?;

        ctl(&config, &["start"]).map_err(ErroDriver::Provisionamento)?;

        // As portas provam a subida; o s2s em TLS direto não
        // existe no 0.12, então só três são cobradas aqui —
        // mais a do WebSocket, quando a capacidade foi
        // declarada.
        let limite = Instant::now() + Duration::from_secs(15);
        let mut esperadas = vec![p_c2s, p_direta, p_s2s];
        if let Some(p) = p_ws {
            esperadas.push(p);
        }
        for p in esperadas {
            loop {
                if TcpStream::connect(("127.0.0.1", p)).is_ok() {
                    break;
                }
                if Instant::now() > limite {
                    return Err(ErroDriver::PortaNaoAbriu(format!(
                        "porta {p} não abriu; log: {}",
                        rabo_do_log(&dir.join("prosody.log"))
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
        ctl(
            &config,
            &["register", USUARIO_SERVICO, &pedido.dominio, &senha_servico],
        )
        .map_err(ErroDriver::Provisionamento)?;

        let mut contas = HashSet::new();
        contas.insert(USUARIO_SERVICO.to_string());
        self.caps = pedido.capacidades.clone();
        self.estado = Estado::Provisionada(Box::new(Instancia {
            dir: dir.to_path_buf(),
            config,
            log: dir.join("prosody.log"),
            pidfile: dir.join("prosody.pid"),
            dominio: pedido.dominio.clone(),
            enderecos: Enderecos {
                host: "127.0.0.1".to_string(),
                c2s_starttls: Some(p_c2s),
                c2s_direct_tls: Some(p_direta),
                s2s_starttls: Some(p_s2s),
                s2s_direct_tls: None,
                c2s_websocket: p_ws,
            },
            senha_servico,
            contas,
        }));
        Ok(())
    }
}

/// A consulta de disco do driver: entra com a conta de
/// serviço e pergunta `disco#info`/`disco#items` ao próprio
/// servidor, com as mesmas peças do agente validador
/// (STARTTLS contra a CA da bancada + SCRAM-SHA-256).
pub(crate) fn consultar_disco(
    porta: u16,
    dominio: &str,
    senha: &str,
    ca_der: &[u8],
) -> Result<AnuncioDisco, String> {
    // Prazo folgado: o driver divide a máquina com outras
    // instâncias da bancada durante a suíte.
    let prazo = Duration::from_secs(15);
    let sock = conexao::conectar_tcp("127.0.0.1", porta, prazo).map_err(|e| e.to_string())?;
    let mut con = conexao::conexao_clara(sock);
    let mut scram = ScramCliente::new(USUARIO_SERVICO, senha);

    abrir_stream(&mut con, dominio)?;
    let features = esperar_features(&mut con)?;
    if !features.contains("starttls") {
        return Err(format!("sem starttls nas features: {features}"));
    }
    con.escrever("<starttls xmlns='urn:ietf:params:xml:ns:xmpp-tls'/>")
        .map_err(|e| e.to_string())?;
    esperar_elemento(&mut con, |el| el.contains("<proceed"))?;
    let sock = con
        .soquete
        .take()
        .ok_or("socket guardado ausente na subida STARTTLS")?;
    let raiz = conexao::raiz_de_der(ca_der)?;
    let mut con = conexao::subir_tls(sock, dominio, raiz)?;

    disco_apos_tls(&mut con, dominio, &mut scram)
}

/// A consulta de disco pela porta de Direct TLS: o
/// mesmo fluxo pós-TLS, sem a subida STARTTLS. É a via
/// que o driver do Burburinho usa — a subida STARTTLS
/// da 5222 dele tem um defeito de corrida no handshake
/// (burburinho#65) e o disco, que é leitura de bancada,
/// não precisa medir o defeito de novo a cada consulta;
/// quem mede o defeito é o passo C1 da rodada c2s.
pub(crate) fn consultar_disco_tls_direto(
    porta: u16,
    dominio: &str,
    senha: &str,
    ca_der: &[u8],
) -> Result<AnuncioDisco, String> {
    let prazo = Duration::from_secs(15);
    let sock = conexao::conectar_tcp("127.0.0.1", porta, prazo).map_err(|e| e.to_string())?;
    let raiz = conexao::raiz_de_der(ca_der)?;
    let mut con = conexao::subir_tls(sock, dominio, raiz)?;
    let mut scram = ScramCliente::new(USUARIO_SERVICO, senha);
    disco_apos_tls(&mut con, dominio, &mut scram)
}

/// O trecho comum das duas consultas: com o TLS já de
/// pé, autentica a conta de serviço por SCRAM-SHA-256,
/// faz o bind e lê `disco#info`/`disco#items` do
/// domínio.
fn disco_apos_tls(
    con: &mut Conexao,
    dominio: &str,
    scram: &mut ScramCliente,
) -> Result<AnuncioDisco, String> {
    abrir_stream(con, dominio)?;
    let features = esperar_features(con)?;
    if !features.contains("SCRAM-SHA-256") {
        return Err(format!("sem SCRAM-SHA-256 nas features: {features}"));
    }
    let primeiro = scram.primeiro();
    con.escrever(&format!(
        "<auth xmlns='urn:ietf:params:xml:ns:xmpp-sasl' mechanism='SCRAM-SHA-256'>{primeiro}</auth>"
    ))
    .map_err(|e| e.to_string())?;
    let challenge = esperar_elemento(con, |el| el.contains("<challenge"))?;
    let corpo = texto_do_elemento(&challenge);
    let resposta = scram.responder(&corpo)?;
    con.escrever(&format!(
        "<response xmlns='urn:ietf:params:xml:ns:xmpp-sasl'>{resposta}</response>"
    ))
    .map_err(|e| e.to_string())?;
    let sucesso = esperar_elemento(con, |el| el.contains("<success"))?;
    scram.conferir_sucesso(&texto_do_elemento(&sucesso))?;

    abrir_stream(con, dominio)?;
    let _ = esperar_features(con)?;
    con.escrever(
        "<iq type='set' id='bind-disco'><bind xmlns='urn:ietf:params:xml:ns:xmpp-bind'><resource>disco</resource></bind></iq>",
    )
    .map_err(|e| e.to_string())?;
    esperar_elemento(con, |el| {
        el.contains("id='bind-disco'") || el.contains("id=\"bind-disco\"")
    })?;

    con.escrever(&format!(
        "<iq type='get' to='{dominio}' id='disco-info'><query xmlns='http://jabber.org/protocol/disco#info'/></iq>"
    ))
    .map_err(|e| e.to_string())?;
    let info = esperar_elemento(con, |el| {
        el.contains("<iq") && (el.contains("id='disco-info'") || el.contains("id=\"disco-info\""))
    })?;
    con.escrever(&format!(
        "<iq type='get' to='{dominio}' id='disco-items'><query xmlns='http://jabber.org/protocol/disco#items'/></iq>"
    ))
    .map_err(|e| e.to_string())?;
    let items = esperar_elemento(con, |el| {
        el.contains("<iq") && (el.contains("id='disco-items'") || el.contains("id=\"disco-items\""))
    })?;
    let _ = con.escrever("</stream:stream>");
    Ok(AnuncioDisco { info, items })
}

fn abrir_stream(con: &mut Conexao, dominio: &str) -> Result<(), String> {
    con.escrever(&format!(
        "<stream:stream to='{dominio}' xmlns='jabber:client' xmlns:stream='http://etherx.jabber.org/streams' version='1.0'>"
    ))
    .map_err(|e| e.to_string())
}

fn esperar_features(con: &mut Conexao) -> Result<String, String> {
    esperar_elemento(con, |el| el.contains("stream:features"))
}

fn esperar_elemento(con: &mut Conexao, pred: impl Fn(&str) -> bool) -> Result<String, String> {
    loop {
        match con.leitor.proximo() {
            Ok(Some(EventoXml::Elemento(el))) => {
                if pred(&el) {
                    return Ok(el);
                }
            }
            Ok(Some(_)) => {}
            Ok(None) => return Err("fim do stream".to_string()),
            Err(e) => return Err(format!("leitura: {e:?}")),
        }
    }
}

fn texto_do_elemento(el: &str) -> String {
    let inicio = el.find('>').map(|i| i + 1).unwrap_or(0);
    let fim = el.rfind('<').unwrap_or(el.len());
    if fim > inicio {
        el[inicio..fim].to_string()
    } else {
        String::new()
    }
}

#[cfg(test)]
mod testes_instalacao {
    use super::*;

    /// As funções da instalação persistente leem o
    /// ambiente (`E2E_PROSODY_HOME`, `HOME`): os testes
    /// apontam os dois pra árvores temporárias próprias
    /// e restauram no fim. Um cadeado serializa os casos,
    /// porque o ambiente é global ao processo.
    static CADEADO: std::sync::Mutex<()> = std::sync::Mutex::new(());

    // SAFETY: os testes deste módulo são serializados
    // pelo CADEADO e nenhum outro teste do binário lê
    // estas variáveis; cada caso restaura o ambiente.
    unsafe fn definir(chave: &str, valor: &Path) {
        unsafe { std::env::set_var(chave, valor) }
    }

    // SAFETY: idem `definir`.
    unsafe fn remover(chave: &str) {
        unsafe { std::env::remove_var(chave) }
    }

    fn arvore_temporaria(rotulo: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("e2e-prosody-inst-{rotulo}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).expect("cria árvore");
        d
    }

    #[test]
    fn base_respeita_o_desvio_e_o_padrao_da_home() {
        let _g = CADEADO.lock().expect("cadeado");
        let desvio = arvore_temporaria("desvio");
        unsafe { definir("E2E_PROSODY_HOME", &desvio) };
        assert_eq!(base_prosody(), desvio);
        unsafe { remover("E2E_PROSODY_HOME") };

        let home = arvore_temporaria("home");
        unsafe { definir("HOME", &home) };
        assert_eq!(
            base_prosody(),
            home.join(".local")
                .join(format!("prosody-{VERSAO_PROSODY}"))
        );
        assert_eq!(
            ctl_bin(),
            home.join(".local").join("bin").join("prosodyctl")
        );
    }

    #[test]
    fn versao_vem_do_marcador_da_arvore() {
        let _g = CADEADO.lock().expect("cadeado");
        let base = arvore_temporaria("marcador");
        unsafe { definir("E2E_PROSODY_HOME", &base) };

        // Sem marcador: erro nomeando a instalação.
        let erro = versao_instalada().expect_err("sem marcador é erro");
        assert!(
            format!("{erro:?}").contains("instalar-prosody-persistente"),
            "{erro:?}"
        );

        // Com marcador: a versão volta limpa, sem o
        // fim de linha do arquivo.
        fs::write(base.join("VERSAO-PACOTE"), "0.12.4-1build3\n").expect("marcador");
        assert_eq!(versao_instalada().expect("versão"), VERSAO_PROSODY);
        unsafe { remover("E2E_PROSODY_HOME") };
    }

    /// Planta um `prosodyctl` falso na home dada: um
    /// script com o corpo pedido, executável.
    fn ctl_falso(home: &Path, corpo: &str) {
        let bin = home.join(".local").join("bin");
        fs::create_dir_all(&bin).expect("bin da home falsa");
        let ctl = bin.join("prosodyctl");
        fs::write(&ctl, format!("#!/bin/sh\n{corpo}\n")).expect("ctl falso");
        fs::set_permissions(&ctl, fs::Permissions::from_mode(0o755)).expect("permissão do ctl");
    }

    #[test]
    fn ctl_devolve_saida_e_erro_da_ferramenta() {
        let _g = CADEADO.lock().expect("cadeado");
        let home = arvore_temporaria("ctl-ok");
        ctl_falso(&home, "echo saida-da-ferramenta\nexit 0");
        unsafe { definir("HOME", &home) };
        let ok = ctl(Path::new("cfg.lua"), &["start"]).expect("ctl ok");
        assert!(ok.contains("saida-da-ferramenta"), "{ok}");
        ctl_falso(&home, "echo motivo\nexit 3");
        let erro = ctl(Path::new("cfg.lua"), &["start"]).expect_err("ctl com erro");
        assert!(erro.contains("saiu"), "{erro}");
        assert!(erro.contains("motivo"), "{erro}");
        unsafe { remover("HOME") };
    }

    #[test]
    fn ctl_respeita_o_prazo_da_bancada() {
        // O mutante que troca a guarda do prazo por
        // `true` só morre aqui: sem o prazo, esta
        // chamada nunca volta (foi o travamento do
        // ticket #21). O ctl falso dorme muito além do
        // prazo; quem tem que encerrar a espera é a
        // bancada, no PRAZO_CTL dela.
        let _g = CADEADO.lock().expect("cadeado");
        let home = arvore_temporaria("ctl-prazo");
        ctl_falso(&home, "sleep 300");
        unsafe { definir("HOME", &home) };
        let t0 = Instant::now();
        let erro = ctl(Path::new("cfg.lua"), &["start"]).expect_err("ctl estourado");
        let decorrido = t0.elapsed();
        assert!(erro.contains("excedeu o prazo"), "{erro}");
        assert!(
            decorrido < Duration::from_secs(120),
            "a bancada esperou {decorrido:?} por uma ferramenta travada"
        );
        unsafe { remover("HOME") };
    }
}
