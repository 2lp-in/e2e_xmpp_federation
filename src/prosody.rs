//! O driver do Prosody (ticket #6): o harness descartável
//! do servidor real pinado, implementando o contrato do
//! ticket #5. O desenho mora em `docs/prosody.md`.
//!
//! A instância é um contêiner descartável por
//! provisionamento (ticket #39), com diretório, config,
//! dados, certificados e log próprios sob o temporário
//! do sistema, montados no contêiner no mesmo caminho —
//! a imagem executada é a do artefato pinado
//! (`docs/conteineres.md`).

use std::collections::HashSet;
use std::fs;
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use rustls::pki_types::{CertificateDer, PrivateKeyDer};

use crate::agente::conexao::{self, Conexao};
use crate::agente::scram::ScramCliente;
use crate::agente::stanza::{ErroLeitura, EventoXml};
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

/// A imagem do artefato pinado no storage local do
/// runtime: `localhost/e2e-prosody:<versão>`, construída
/// pela receita de `scripts/construir-imagens-bancada.sh`
/// da mesma closure de pacotes da antiga extração pra
/// home (aposentada no ticket #39).
fn imagem_prosody() -> String {
    format!("localhost/e2e-prosody:{VERSAO_PROSODY}")
}

/// A versão do artefato como a receita a registrou: o
/// rótulo `org.e2e.versao-pacote` da imagem, gravado dos
/// metadados do próprio `.deb` na construção. O
/// provisionar confere a imagem contra o pino e recusa
/// versão diferente: a bancada roda o que está
/// registrado, não o que a máquina tiver um dia.
fn conferir_imagem() -> Result<(), ErroDriver> {
    let imagem = imagem_prosody();
    match crate::conteiner::rotulo_imagem(&imagem, "org.e2e.versao-pacote") {
        Ok(Some(v)) if v == VERSAO_PROSODY => Ok(()),
        Ok(Some(v)) => Err(ErroDriver::Provisionamento(format!(
            "imagem do prosody é {v:?}, o pinado é {VERSAO_PROSODY}"
        ))),
        Ok(None) => Err(ErroDriver::Provisionamento(format!(
            "imagem do prosody não encontrada ({imagem}); \
             rode scripts/construir-imagens-bancada.sh"
        ))),
        Err(e) => Err(ErroDriver::Provisionamento(format!(
            "conferindo a imagem do prosody: {e}"
        ))),
    }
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
    container: String,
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

/// Registra uma conta na instância por um contêiner
/// descartável com a mesma montagem dela: o `prosodyctl
/// register` é escrita offline no diretório de dados, e
/// entrar no contêiner da instância pediria `setns` —
/// recusada pelo ambiente (ticket #39). Quem decide o
/// prazo é a bancada, pela disciplina do módulo
/// `conteiner` (a lição do ticket #21).
fn registrar(
    dir: &Path,
    config: &Path,
    usuario: &str,
    dominio: &str,
    senha: &str,
) -> Result<String, String> {
    crate::conteiner::executar_descartavel(
        &imagem_prosody(),
        &[crate::conteiner::Montagem {
            origem: dir.to_path_buf(),
            destino: dir.to_path_buf(),
            somente_leitura: false,
        }],
        &[],
        &[
            "prosodyctl".to_string(),
            "--config".to_string(),
            config.display().to_string(),
            "register".to_string(),
            usuario.to_string(),
            dominio.to_string(),
            senha.to_string(),
        ],
        None,
    )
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
        // a versão registrada no rótulo da imagem, gravada
        // dos metadados do próprio pacote na construção.
        conferir_imagem()?;

        let n = CONTADOR.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("e2e-prosody-{}-{n}", std::process::id()));
        let resultado = self.subir_instancia(&dir, pedido);
        if let Err(e) = resultado {
            // Provisionamento que falhou não deixa instância
            // pela metade: a subida já derrubou o contêiner
            // dela; aqui some a árvore.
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
        registrar(&inst.dir, &inst.config, usuario, &dominio, senha).map_err(ErroDriver::Conta)?;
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
        crate::conteiner::parar_remover(&inst.container);
        // O fato cobrado é o contêiner ausente, conferido
        // pelo runtime: se a própria conferência falhar,
        // a ausência não está provada e o fato é falso.
        let processo_ausente = matches!(crate::conteiner::existe(&inst.container), Ok(false));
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
        let modulos_pep = if pedido.capacidades.pep {
            ", \"pep\""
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
             modules_enabled = {{ \"roster\", \"saslauth\", \"tls\", \"dialback\", \"disco\", \"carbons\", \"mam\", \"smacks\", \"ping\"{modulos_ws}{modulos_pep} }}\n\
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
            modulos_pep = modulos_pep,
        );
        fs::write(&config, texto)
            .map_err(|e| ErroDriver::Provisionamento(format!("config: {e}")))?;

        // A instância sobe como contêiner: o diretório
        // montado no mesmo caminho que tem no host (a
        // config acima vale byte a byte dentro dele) e o
        // Prosody em primeiro plano como processo
        // principal (`-F`). Daqui em diante, qualquer
        // erro derruba o contêiner antes de voltar.
        let nome = format!(
            "e2e-prosody-{}-{}",
            std::process::id(),
            CONTADOR.load(Ordering::SeqCst)
        );
        let resultado = self.rodar_instancia(dir, &config, &nome, (p_c2s, p_direta, p_s2s, p_ws));
        if let Err(e) = resultado {
            crate::conteiner::parar_remover(&nome);
            return Err(e);
        }

        let senha_servico = format!(
            "bancada-{}-{}",
            std::process::id(),
            CONTADOR.load(Ordering::SeqCst)
        );
        if let Err(e) = registrar(
            dir,
            &config,
            USUARIO_SERVICO,
            &pedido.dominio,
            &senha_servico,
        ) {
            crate::conteiner::parar_remover(&nome);
            return Err(ErroDriver::Provisionamento(e));
        }

        let mut contas = HashSet::new();
        contas.insert(USUARIO_SERVICO.to_string());
        self.caps = pedido.capacidades.clone();
        self.estado = Estado::Provisionada(Box::new(Instancia {
            dir: dir.to_path_buf(),
            config,
            log: dir.join("prosody.log"),
            container: nome,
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

    /// Sobe o contêiner da instância e cobra as portas
    /// dele: são elas que provam a subida.
    fn rodar_instancia(
        &self,
        dir: &Path,
        config: &Path,
        nome: &str,
        portas: (u16, u16, u16, Option<u16>),
    ) -> Result<(), ErroDriver> {
        let (p_c2s, p_direta, p_s2s, p_ws) = portas;
        crate::conteiner::subir_destacado(
            nome,
            &imagem_prosody(),
            &[crate::conteiner::Montagem {
                origem: dir.to_path_buf(),
                destino: dir.to_path_buf(),
                somente_leitura: false,
            }],
            &[],
            &[
                "prosody".to_string(),
                "--config".to_string(),
                config.display().to_string(),
                "-F".to_string(),
            ],
        )
        .map_err(ErroDriver::Provisionamento)?;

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

    disco_apos_tls(&mut con, dominio, USUARIO_SERVICO, senha)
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
    disco_apos_tls(&mut con, dominio, USUARIO_SERVICO, senha)
}

/// O trecho comum das duas consultas: com o TLS já de
/// pé, autentica a conta de serviço, faz o bind e lê
/// `disco#info`/`disco#items` do domínio. A autenticação
/// é SCRAM-SHA-256 quando o servidor o anuncia; sem ele,
/// PLAIN sobre o TLS já estabelecido — o fallback
/// medido do ticket #8 (o Openfire 5.1.2 pinado não
/// anuncia SCRAM-SHA-256), o mesmo do agente validador.
fn disco_apos_tls(
    con: &mut Conexao,
    dominio: &str,
    usuario: &str,
    senha: &str,
) -> Result<AnuncioDisco, String> {
    abrir_stream(con, dominio)?;
    let features = esperar_features(con)?;
    if features.contains("SCRAM-SHA-256") {
        let mut scram = ScramCliente::new(usuario, senha);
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
    } else if features.contains("PLAIN") {
        use base64::Engine;
        let carga = format!("\0{usuario}\0{senha}");
        let b64 = base64::engine::general_purpose::STANDARD.encode(carga.as_bytes());
        con.escrever(&format!(
            "<auth xmlns='urn:ietf:params:xml:ns:xmpp-sasl' mechanism='PLAIN'>{b64}</auth>"
        ))
        .map_err(|e| e.to_string())?;
        let fim = esperar_elemento(con, |el| el.contains("<success") || el.contains("<failure"))?;
        if fim.contains("<failure") {
            return Err(format!("SASL PLAIN recusado no disco: {fim}"));
        }
    } else {
        return Err(format!(
            "sem SCRAM-SHA-256 nem PLAIN nas features: {features}"
        ));
    }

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

/// Prazo total de espera por um elemento neste caminho
/// (disco e autenticação). O soquete lê com prazo curto
/// (50 ms) por desenho, então a espera é um laço: uma
/// leitura vazia NÃO encerra a espera — só o prazo
/// total. (Diagnóstico do ticket #7: sem o laço, a
/// primeira janela de 50 ms era a espera inteira, e o
/// disco contra o ejabberd — BEAM sob contenção —
/// falhava em ~100 ms, muito antes dos 15 s que o
/// caminho do disco declara.)
const PRAZO_ESPERA_ELEMENTO: Duration = Duration::from_secs(15);

fn esperar_elemento(con: &mut Conexao, pred: impl Fn(&str) -> bool) -> Result<String, String> {
    esperar_elemento_ate(con, pred, PRAZO_ESPERA_ELEMENTO)
}

fn esperar_elemento_ate(
    con: &mut Conexao,
    pred: impl Fn(&str) -> bool,
    prazo: Duration,
) -> Result<String, String> {
    let limite = Instant::now() + prazo;
    loop {
        match con.leitor.proximo() {
            Ok(Some(EventoXml::Elemento(el))) => {
                if pred(&el) {
                    return Ok(el);
                }
            }
            Ok(Some(_)) => {}
            Ok(None) => return Err("fim do stream".to_string()),
            Err(ErroLeitura::Timeout) => {
                if Instant::now() >= limite {
                    return Err("leitura: Timeout".to_string());
                }
            }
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
mod testes_imagem {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// A conferência da imagem fala com o runtime pela
    /// variável `E2E_PODMAN_BIN`: os testes apontam pra um
    /// runtime falso e restauram no fim. Um cadeado
    /// serializa os casos, porque o ambiente é global ao
    /// processo.
    use crate::conteiner::CADEADO_TESTES as CADEADO;

    // SAFETY: os testes deste módulo são serializados
    // pelo CADEADO e nenhum outro teste do binário lê
    // esta variável; cada caso restaura o ambiente.
    unsafe fn definir_podman(caminho: &Path) {
        unsafe { std::env::set_var("E2E_PODMAN_BIN", caminho) }
    }

    // SAFETY: idem `definir_podman`.
    unsafe fn limpar_podman() {
        unsafe { std::env::remove_var("E2E_PODMAN_BIN") }
    }

    fn podman_falso(corpo: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "e2e-prosody-img-{}-{}",
            std::process::id(),
            corpo.len()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("dir do falso");
        let bin = dir.join("podman-falso");
        fs::write(&bin, format!("#!/bin/sh\n{corpo}\n")).expect("falso");
        fs::set_permissions(&bin, fs::Permissions::from_mode(0o755)).expect("permissão");
        bin
    }

    #[test]
    fn imagem_carrega_o_pino_no_nome() {
        assert_eq!(
            imagem_prosody(),
            format!("localhost/e2e-prosody:{VERSAO_PROSODY}")
        );
    }

    #[test]
    fn conferencia_aceita_o_rotulo_do_pino_e_recusa_o_resto() {
        let _g = CADEADO.lock().expect("cadeado");

        // Rótulo igual ao pino: confere.
        let bin = podman_falso(&format!("echo {VERSAO_PROSODY}"));
        unsafe { definir_podman(&bin) };
        conferir_imagem().expect("imagem do pino confere");

        // Rótulo diferente: erro nomeando as duas versões.
        let bin = podman_falso("echo 9.9.9-outra");
        unsafe { definir_podman(&bin) };
        let erro = conferir_imagem().expect_err("versão diferente é erro");
        assert!(format!("{erro:?}").contains("9.9.9-outra"), "{erro:?}");
        assert!(format!("{erro:?}").contains(VERSAO_PROSODY), "{erro:?}");

        // Sem imagem: o `image exists` sai 1 e o erro
        // nomeia a receita.
        let bin = podman_falso("if [ \"$1 $2\" = \"image exists\" ]; then exit 1; fi\nexit 125");
        unsafe { definir_podman(&bin) };
        let erro = conferir_imagem().expect_err("sem imagem é erro");
        assert!(
            format!("{erro:?}").contains("construir-imagens-bancada"),
            "{erro:?}"
        );
        unsafe { limpar_podman() };
    }
}

#[cfg(test)]
mod testes_espera {
    use super::*;
    use crate::agente::stanza::LeitorXml;
    use std::io::Read;

    /// Leitor roteirizado: devolve `timeouts` leituras
    /// vazias (TimedOut), depois serve `dados` e, no
    /// fim, EOF — ou um erro fatal imediato, se
    /// `fatal` estiver ligado.
    struct LeitorRoteirizado {
        timeouts: usize,
        dados: Vec<u8>,
        pos: usize,
        fatal: bool,
    }

    impl LeitorRoteirizado {
        fn com(dados: &str, timeouts: usize) -> Self {
            LeitorRoteirizado {
                timeouts,
                dados: dados.as_bytes().to_vec(),
                pos: 0,
                fatal: false,
            }
        }
    }

    impl Read for LeitorRoteirizado {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            if self.fatal {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::ConnectionReset,
                    "corte roteirizado",
                ));
            }
            if self.timeouts > 0 {
                self.timeouts -= 1;
                return Err(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    "vazio roteirizado",
                ));
            }
            if self.pos >= self.dados.len() {
                return Ok(0);
            }
            let n = buf.len().min(self.dados.len() - self.pos);
            buf[..n].copy_from_slice(&self.dados[self.pos..self.pos + n]);
            self.pos += n;
            Ok(n)
        }
    }

    fn conexao_com(leitor: LeitorRoteirizado) -> Conexao {
        Conexao {
            leitor: LeitorXml::new(Box::new(leitor) as Box<dyn Read + Send>),
            escritor: Box::new(std::io::sink()),
            soquete: None,
        }
    }

    #[test]
    fn espera_sobrevive_a_leituras_vazias_ate_o_elemento() {
        // Três janelas vazias antes do dado: a espera
        // antiga morria na primeira; a nova chega ao
        // elemento, pulando o que não casa.
        let leitor = LeitorRoteirizado::com(
            "<presence/><stream:features><mechanisms/></stream:features>",
            3,
        );
        let mut con = conexao_com(leitor);
        let el = esperar_elemento_ate(
            &mut con,
            |e| e.contains("stream:features"),
            Duration::from_secs(5),
        )
        .expect("o elemento chega depois das janelas vazias");
        assert!(el.contains("stream:features"), "{el}");
    }

    #[test]
    fn espera_desiste_no_prazo_total_com_o_erro_de_sempre() {
        let leitor = LeitorRoteirizado::com("", usize::MAX);
        let mut con = conexao_com(leitor);
        let inicio = Instant::now();
        let erro = esperar_elemento_ate(&mut con, |_| true, Duration::from_millis(200))
            .expect_err("sem dado nenhum, a espera expira");
        assert_eq!(erro, "leitura: Timeout");
        assert!(
            inicio.elapsed() >= Duration::from_millis(200),
            "desistiu antes do prazo: {:?}",
            inicio.elapsed()
        );
    }

    #[test]
    fn erro_fatal_de_leitura_nao_vira_espera() {
        let mut leitor = LeitorRoteirizado::com("", 0);
        leitor.fatal = true;
        let mut con = conexao_com(leitor);
        let inicio = Instant::now();
        let erro = esperar_elemento_ate(&mut con, |_| true, Duration::from_secs(30))
            .expect_err("erro fatal encerra na hora");
        assert!(erro.starts_with("leitura: Io"), "{erro}");
        assert!(
            inicio.elapsed() < Duration::from_secs(5),
            "erro fatal esperou: {:?}",
            inicio.elapsed()
        );
    }
}
