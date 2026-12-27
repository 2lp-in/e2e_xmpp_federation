//! O driver do ejabberd (ticket #7): o harness
//! descartável do servidor real pinado, implementando o
//! contrato do ticket #5. O desenho mora em
//! `docs/ejabberd.md`.
//!
//! A instância é um contêiner descartável por
//! provisionamento (molde do ticket #39), com diretório,
//! config, certificados e log próprios sob o temporário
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

use crate::driver::{
    AnuncioDisco, Capacidades, CenarioCertificado, Driver, Enderecos, ErroDriver, LinhaLog, Pedido,
    ProvaDesmontagem,
};
use crate::peer::Rede;
use crate::peer::VarianteCert;
use crate::peer::cert::{CaBancada, folha_autoassinada};

/// A versão pinada do artefato (pacote Ubuntu 24.04). O
/// provisionar confere a imagem contra esta constante:
/// a bancada roda o que está registrado, não o que a
/// máquina tiver um dia.
pub const VERSAO_EJABBERD: &str = "23.10-1";

/// A imagem do artefato pinado no storage local do
/// runtime: `localhost/e2e-ejabberd:<versão>`, construída
/// pela receita de `scripts/construir-imagens-bancada.sh`
/// da closure de pacotes do `.deb` pinado.
fn imagem_ejabberd() -> String {
    format!("localhost/e2e-ejabberd:{VERSAO_EJABBERD}")
}

/// A versão do artefato como a receita a registrou: o
/// rótulo `org.e2e.versao-pacote` da imagem, gravado dos
/// metadados do próprio `.deb` na construção. O
/// provisionar confere a imagem contra o pino e recusa
/// versão diferente: a bancada roda o que está
/// registrado, não o que a máquina tiver um dia.
fn conferir_imagem() -> Result<(), ErroDriver> {
    let imagem = imagem_ejabberd();
    match crate::conteiner::rotulo_imagem(&imagem, "org.e2e.versao-pacote") {
        Ok(Some(v)) if v == VERSAO_EJABBERD => Ok(()),
        Ok(Some(v)) => Err(ErroDriver::Provisionamento(format!(
            "imagem do ejabberd é {v:?}, o pinado é {VERSAO_EJABBERD}"
        ))),
        Ok(None) => Err(ErroDriver::Provisionamento(format!(
            "imagem do ejabberd não encontrada ({imagem}); \
             rode scripts/construir-imagens-bancada.sh"
        ))),
        Err(e) => Err(ErroDriver::Provisionamento(format!(
            "conferindo a imagem do ejabberd: {e}"
        ))),
    }
}

const USUARIO_SERVICO: &str = "bancada";

static CONTADOR: AtomicU64 = AtomicU64::new(0);

/// O `inetrc` que o pacote instala em `/etc/ejabberd`:
/// o `ejabberdctl` aponta o resolvedor do Erlang pro
/// `inetrc` do diretório de configuração, e a instância
/// aponta o diretório de configuração pra si — sem o
/// arquivo, toda subida nasce com um erro do
/// `inet_config` no log. O conteúdo é o do pacote,
/// byte a byte.
const INETRC: &str = "{lookup,[\"file\",\"native\"]}.\n\
                      {host,{127,0,0,1}, [\"localhost\",\"hostalias\"]}.\n\
                      {file, resolv, \"/etc/resolv.conf\"}.\n";

/// De onde vem a CA que emite a folha do ejabberd:
/// própria do driver, ou a `Rede` do peer — a segunda
/// forma é a que deixa a rodada s2s federar por
/// EXTERNAL com uma âncora só pros dois lados.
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
    log: PathBuf,
    container: String,
    no: String,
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

pub struct EjabberdDriver {
    fonte: FonteCa,
    estado: Estado,
    caps: Capacidades,
    logs_guardados: Vec<LinhaLog>,
}

impl EjabberdDriver {
    pub fn novo() -> EjabberdDriver {
        EjabberdDriver {
            fonte: FonteCa::Propria(Box::new(CaBancada::nova())),
            estado: Estado::NaoProvisionada,
            caps: Capacidades::default(),
            logs_guardados: Vec::new(),
        }
    }

    pub fn da_rede(rede: &Arc<Rede>) -> EjabberdDriver {
        EjabberdDriver {
            fonte: FonteCa::DaRede(rede.clone()),
            estado: Estado::NaoProvisionada,
            caps: Capacidades::default(),
            logs_guardados: Vec::new(),
        }
    }

    pub fn ca_der(&self) -> Vec<u8> {
        self.fonte.der()
    }
}

impl Default for EjabberdDriver {
    fn default() -> Self {
        Self::novo()
    }
}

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

/// As montagens de toda contêiner da instância: o
/// diretório dela no mesmo caminho (a configuração
/// gerada vale byte a byte) e o `home` dela sobre o
/// `/var/lib/ejabberd` da imagem — é lá que a usuária
/// do ejabberd guarda o cookie do Erlang, e o cookie é
/// o que amarra o contêiner irmão do `ejabberdctl` ao
/// nó vivo da instância.
fn montagens(inst_dir: &Path) -> Vec<crate::conteiner::Montagem> {
    vec![
        crate::conteiner::Montagem {
            origem: inst_dir.to_path_buf(),
            destino: inst_dir.to_path_buf(),
            somente_leitura: false,
        },
        crate::conteiner::Montagem {
            origem: inst_dir.join("home"),
            destino: PathBuf::from("/var/lib/ejabberd"),
            somente_leitura: false,
        },
    ]
}

/// O ambiente de toda contêiner da instância: os
/// caminhos do ejabberd apontados pro diretório dela
/// (configuração, spool do mnesia e logs), o `HOME`
/// no caminho do cookie e o nome do nó Erlang —
/// **único por instância**: o nome padrão
/// (`ejabberd@localhost`) é um recurso único na rede
/// host (o epmd é um só), e duas instâncias com o
/// mesmo nome se recusam mutuamente na subida —
/// medido no spike do ticket, com uma instância
/// esquecida de pé bloqueando a seguinte. Os valores
/// são caminhos porque é o que o módulo de
/// contêineres aceita; o nome do nó viaja como
/// caminho por forma, e o conteúdo é o nome.
fn ambiente(inst_dir: &Path, no: &str) -> Vec<(&'static str, PathBuf)> {
    vec![
        ("CONFIG_DIR", inst_dir.to_path_buf()),
        ("SPOOL_DIR", inst_dir.join("spool")),
        ("LOGS_DIR", inst_dir.to_path_buf()),
        ("HOME", PathBuf::from("/var/lib/ejabberd")),
        ("ERLANG_NODE_ARG", PathBuf::from(no)),
    ]
}

fn ambiente_refs<'a>(ambiente: &'a [(&'static str, PathBuf)]) -> Vec<(&'a str, &'a Path)> {
    ambiente.iter().map(|(k, v)| (*k, v.as_path())).collect()
}

/// Registra uma conta na instância por um contêiner
/// descartável irmão: o `ejabberdctl register` fala com
/// o nó vivo pela distribuição Erlang (o cookie mora no
/// `home` montado dos dois lados) — entrar no contêiner
/// da instância pediria `setns`, recusada pelo ambiente
/// (ticket #39). Via medida no spike do ticket #7:
/// status e register responderam do irmão, e a
/// duplicada devolveu o conflito nomeado pelo próprio
/// ejabberd.
fn registrar(
    dir: &Path,
    no: &str,
    usuario: &str,
    dominio: &str,
    senha: &str,
) -> Result<String, String> {
    let amb = ambiente(dir, no);
    crate::conteiner::executar_descartavel(
        &imagem_ejabberd(),
        &montagens(dir),
        &ambiente_refs(&amb),
        &[
            "ejabberdctl".to_string(),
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

impl Driver for EjabberdDriver {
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
        let dir = std::env::temp_dir().join(format!("e2e-ejabberd-{}-{n}", std::process::id()));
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
        let no = inst.no.clone();
        registrar(&inst.dir, &no, usuario, &dominio, senha).map_err(ErroDriver::Conta)?;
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
        crate::prosody::consultar_disco(porta, &dominio, &senha, &ca_der).map_err(ErroDriver::Disco)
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

impl EjabberdDriver {
    fn subir_instancia(&mut self, dir: &Path, pedido: &Pedido) -> Result<(), ErroDriver> {
        let certs = dir.join("certs");
        fs::create_dir_all(&certs)
            .and_then(|_| fs::create_dir_all(dir.join("spool")))
            .and_then(|_| fs::create_dir_all(dir.join("home")))
            .map_err(|e| ErroDriver::Provisionamento(format!("criar diretório: {e}")))?;

        // A folha da CA da bancada, no formato que o
        // ejabberd lê: cadeia e chave no mesmo PEM
        // (`certfiles`), e a CA sozinha pro `ca_file`
        // que ancora a confiança s2s.
        let (cadeia, chave) = self.fonte.folha(&pedido.dominio, pedido.cenario);
        let mut folha_pem = String::new();
        for c in &cadeia {
            folha_pem.push_str(&pem("CERTIFICATE", c.as_ref()));
        }
        folha_pem.push_str(&pem("PRIVATE KEY", chave.secret_der()));
        let folha_path = certs.join(format!("{}.pem", pedido.dominio));
        let ca_path = certs.join("ca.pem");
        let ca_der = if pedido.cenario == CenarioCertificado::Autoassinado {
            cadeia[0].as_ref().to_vec()
        } else {
            self.fonte.der()
        };
        fs::write(&folha_path, &folha_pem)
            .and_then(|_| fs::write(&ca_path, pem("CERTIFICATE", &ca_der)))
            .map_err(|e| ErroDriver::Provisionamento(format!("certificados: {e}")))?;

        let mut portas = HashSet::new();
        while portas.len() < 4 {
            portas.insert(porta_livre()?);
        }
        let mut it = portas.into_iter();
        let (p_c2s, p_direta, p_s2s, p_s2s_direta) = (
            it.next().unwrap(),
            it.next().unwrap(),
            it.next().unwrap(),
            it.next().unwrap(),
        );

        let config = dir.join("ejabberd.yml");
        let texto = texto_config(dir, &pedido.dominio, (p_c2s, p_direta, p_s2s, p_s2s_direta));
        fs::write(&config, texto)
            .and_then(|_| fs::write(dir.join("inetrc"), INETRC))
            .map_err(|e| ErroDriver::Provisionamento(format!("config: {e}")))?;

        // A instância sobe como contêiner: o diretório
        // montado no mesmo caminho que tem no host (a
        // config acima vale byte a byte dentro dele) e o
        // ejabberd em primeiro plano como processo
        // principal (`ejabberdctl foreground`). Daqui em
        // diante, qualquer erro derruba o contêiner
        // antes de voltar.
        let nome = format!(
            "e2e-ejabberd-{}-{}",
            std::process::id(),
            CONTADOR.load(Ordering::SeqCst)
        );
        let no = format!("{nome}@localhost");
        let amb = ambiente(dir, &no);
        crate::conteiner::subir_destacado(
            &nome,
            &imagem_ejabberd(),
            &montagens(dir),
            &ambiente_refs(&amb),
            &["ejabberdctl".to_string(), "foreground".to_string()],
        )
        .map_err(ErroDriver::Provisionamento)?;

        // As portas provam a subida. O ejabberd é um
        // runtime Erlang inteiro subindo: o spike do
        // ticket mediu ~30 s até os listeners aceitarem,
        // mas a validação mediu 86,9 s de partida
        // interna (log da instância) e 110 s de
        // provisionamento total sob a contenção real
        // desta VM compartilhada — o prazo cobre a
        // medição com folga, e o rabo do log entra na
        // evidência se ele estourar.
        let limite = Instant::now() + Duration::from_secs(300);
        for p in [p_c2s, p_direta, p_s2s, p_s2s_direta] {
            loop {
                if TcpStream::connect(("127.0.0.1", p)).is_ok() {
                    break;
                }
                if Instant::now() > limite {
                    crate::conteiner::parar_remover(&nome);
                    return Err(ErroDriver::PortaNaoAbriu(format!(
                        "porta {p} não abriu; log: {}",
                        rabo_do_log(&dir.join("ejabberd.log"))
                    )));
                }
                std::thread::sleep(Duration::from_millis(200));
            }
        }

        let senha_servico = format!(
            "bancada-{}-{}",
            std::process::id(),
            CONTADOR.load(Ordering::SeqCst)
        );
        if let Err(e) = registrar(dir, &no, USUARIO_SERVICO, &pedido.dominio, &senha_servico) {
            crate::conteiner::parar_remover(&nome);
            return Err(ErroDriver::Provisionamento(e));
        }

        let mut contas = HashSet::new();
        contas.insert(USUARIO_SERVICO.to_string());
        self.caps = pedido.capacidades.clone();
        self.estado = Estado::Provisionada(Box::new(Instancia {
            dir: dir.to_path_buf(),
            log: dir.join("ejabberd.log"),
            container: nome,
            no,
            dominio: pedido.dominio.clone(),
            enderecos: Enderecos {
                host: "127.0.0.1".to_string(),
                c2s_starttls: Some(p_c2s),
                c2s_direct_tls: Some(p_direta),
                s2s_starttls: Some(p_s2s),
                s2s_direct_tls: Some(p_s2s_direta),
                c2s_websocket: None,
            },
            senha_servico,
            contas,
        }));
        Ok(())
    }
}

/// O texto da configuração da instância, puro: é ele
/// que a subida escreve em `ejabberd.yml`, e os testes
/// daqui o cobram linha a linha — cada listener, cada
/// módulo e cada caminho são fatos medidos contra o
/// 23.10 pinado, não convenção.
///
/// Os fatos que o texto carrega:
/// - o ejabberd não tem opção de log em arquivo na
///   configuração: o caminho do log é o `LOGS_DIR` do
///   ambiente (o `ejabberdctl` o repassa ao lager) —
///   a opção `logfile:` no YAML é recusada com
///   "Unknown option" e a subida morre nela;
/// - os carbons moram no `mod_carboncopy` (o nome
///   histórico): sem ele, o iq de ligar carbons volta
///   service-unavailable; com o nome errado
///   (`mod_carbons`), a subida morre com "unknown
///   ejabberd module";
/// - o stream management mora no `mod_stream_mgmt`:
///   sem ele, a feature nem é anunciada depois do
///   bind e o `<enable>` fica sem resposta;
/// - o `mod_mam` entra com `default: always`: sem
///   ele, o 23.10 não arquiva a conversa de quem não
///   ligou a preferência — e a coreografia C6 mede o
///   arquivo do servidor, não a preferência do
///   cliente (a consulta MAM voltava com 0 resultados).
fn texto_config(dir: &Path, dom: &str, portas: (u16, u16, u16, u16)) -> String {
    let (p_c2s, p_direta, p_s2s, p_s2s_direta) = portas;
    let dir_s = dir.display();
    format!(
        "hosts:\n  - {dom}\n\
         loglevel: info\n\
         ca_file: {dir_s}/certs/ca.pem\n\
         certfiles:\n  - {dir_s}/certs/{dom}.pem\n\
         listen:\n\
         \x20 - port: {p_c2s}\n    ip: 127.0.0.1\n    module: ejabberd_c2s\n    starttls: true\n\
         \x20 - port: {p_direta}\n    ip: 127.0.0.1\n    module: ejabberd_c2s\n    tls: true\n\
         \x20 - port: {p_s2s}\n    ip: 127.0.0.1\n    module: ejabberd_s2s_in\n\
         \x20 - port: {p_s2s_direta}\n    ip: 127.0.0.1\n    module: ejabberd_s2s_in\n    tls: true\n\
         s2s_use_starttls: required\n\
         modules:\n\
         \x20 mod_carboncopy: {{}}\n\
         \x20 mod_disco: {{}}\n\
         \x20 mod_mam:\n    default: always\n\
         \x20 mod_offline: {{}}\n\
         \x20 mod_ping: {{}}\n\
         \x20 mod_roster: {{}}\n\
         \x20 mod_stream_mgmt: {{}}\n",
    )
}

#[cfg(test)]
mod testes {
    use super::{
        FonteCa, ambiente, ambiente_refs, imagem_ejabberd, ler_logs_do_arquivo, montagens, pem,
        porta_livre, rabo_do_log, texto_config,
    };
    use crate::peer::cert::CaBancada;
    use std::path::{Path, PathBuf};

    #[test]
    fn imagem_do_pino_e_o_nome_registrado() {
        // O provisionar procura a imagem por este nome e
        // confere o rótulo dela contra o pino: nome errado
        // é imagem errada, sem meio-termo.
        assert_eq!(imagem_ejabberd(), "localhost/e2e-ejabberd:23.10-1");
    }

    #[test]
    fn der_da_fonte_propria_e_o_der_da_ca() {
        // O DER da fonte é o que ancora o TLS da rodada:
        // vazio ou truncado não é CA nenhuma — e tem que
        // ser byte a byte o DER da CA que a fonte guarda.
        let ca = CaBancada::nova();
        let esperado = ca.der.clone();
        let fonte = FonteCa::Propria(Box::new(ca));
        let der = fonte.der();
        assert_eq!(der, esperado);
        assert!(der.len() > 200, "DER de CA real, não stub: {}", der.len());
        assert_eq!(der[0], 0x30, "DER começa com a SEQUENCE do certificado");
    }

    fn cfg() -> String {
        texto_config(
            Path::new("/tmp/inst"),
            "alfa.test",
            (15222, 15223, 15269, 15270),
        )
    }

    #[test]
    fn config_tem_os_quatro_listeners_nas_portas_sorteadas() {
        let t = cfg();
        assert!(
            t.contains(
                "- port: 15222\n    ip: 127.0.0.1\n    module: ejabberd_c2s\n    starttls: true"
            ),
            "{t}"
        );
        assert!(
            t.contains("- port: 15223\n    ip: 127.0.0.1\n    module: ejabberd_c2s\n    tls: true"),
            "{t}"
        );
        assert!(
            t.contains("- port: 15269\n    ip: 127.0.0.1\n    module: ejabberd_s2s_in\n"),
            "{t}"
        );
        assert!(
            t.contains(
                "- port: 15270\n    ip: 127.0.0.1\n    module: ejabberd_s2s_in\n    tls: true"
            ),
            "{t}"
        );
    }

    #[test]
    fn config_amarra_dominio_certificado_e_ca() {
        let t = cfg();
        assert!(t.contains("hosts:\n  - alfa.test\n"), "{t}");
        assert!(t.contains("ca_file: /tmp/inst/certs/ca.pem\n"), "{t}");
        assert!(
            t.contains("certfiles:\n  - /tmp/inst/certs/alfa.test.pem\n"),
            "{t}"
        );
        assert!(t.contains("s2s_use_starttls: required\n"), "{t}");
    }

    #[test]
    fn config_tem_os_modulos_da_coreografia() {
        let t = cfg();
        for m in [
            "mod_carboncopy: {}",
            "mod_disco: {}",
            "mod_offline: {}",
            "mod_ping: {}",
            "mod_roster: {}",
            "mod_stream_mgmt: {}",
        ] {
            assert!(t.contains(m), "falta {m}: {t}");
        }
        assert!(t.contains("mod_mam:\n    default: always\n"), "{t}");
        assert!(!t.contains("mod_carbons"), "o nome errado não entra: {t}");
        assert!(
            !t.contains("logfile:"),
            "log é pelo LOGS_DIR, não pelo YAML: {t}"
        );
    }

    #[test]
    fn ambiente_aponta_pro_diretorio_e_nomeia_o_no() {
        let amb = ambiente(Path::new("/tmp/inst"), "e2e-ejabberd-1-0@localhost");
        let mapa: std::collections::HashMap<_, _> =
            amb.iter().map(|(k, v)| (*k, v.clone())).collect();
        assert_eq!(mapa["CONFIG_DIR"], PathBuf::from("/tmp/inst"));
        assert_eq!(mapa["SPOOL_DIR"], PathBuf::from("/tmp/inst/spool"));
        assert_eq!(mapa["LOGS_DIR"], PathBuf::from("/tmp/inst"));
        assert_eq!(mapa["HOME"], PathBuf::from("/var/lib/ejabberd"));
        assert_eq!(
            mapa["ERLANG_NODE_ARG"],
            PathBuf::from("e2e-ejabberd-1-0@localhost")
        );
        assert_eq!(amb.len(), 5);
    }

    #[test]
    fn ambiente_refs_espelha_o_ambiente_sem_perder_nada() {
        // O contêiner irmão recebe o ambiente por esta
        // conversão: par perdido aqui é variável que o
        // ejabberdctl não vê — e a conta não nasce.
        let amb = ambiente(Path::new("/tmp/inst"), "e2e-ejabberd-1-0@localhost");
        let refs = ambiente_refs(&amb);
        assert_eq!(refs.len(), amb.len());
        for ((k, v), (rk, rv)) in amb.iter().zip(refs.iter()) {
            assert_eq!(k, rk);
            assert_eq!(v.as_path(), *rv);
        }
    }

    #[test]
    fn pem_e_o_der_em_base64_com_quebra_de_64() {
        // Byte a byte: cabeçalho, base64 quebrado em
        // linhas de 64 colunas, rodapé — é o formato
        // que o ejabberd lê do disco.
        let curto = pem("CERTIFICATE", &[0x30, 0x03, 0x02, 0x01, 0x05]);
        assert_eq!(
            curto,
            "-----BEGIN CERTIFICATE-----\nMAMCAQU=\n-----END CERTIFICATE-----\n"
        );
        let longo = pem("CERTIFICATE", &[0xAB; 60]);
        assert_eq!(
            longo,
            "-----BEGIN CERTIFICATE-----\n\
             q6urq6urq6urq6urq6urq6urq6urq6urq6urq6urq6urq6urq6urq6urq6urq6ur\n\
             q6urq6urq6urq6ur\n\
             -----END CERTIFICATE-----\n"
        );
    }

    #[test]
    fn porta_livre_devolve_porta_ligavel_e_real() {
        let p = porta_livre().expect("sorteia");
        assert!(p > 1024, "porta real de uso, não sentinela: {p}");
        let l = std::net::TcpListener::bind(("127.0.0.1", p))
            .expect("a porta sorteada está livre de verdade");
        drop(l);
    }

    fn arquivo_de_log(linhas: &[&str]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "e2e-ejabberd-testes-{}-{}",
            std::process::id(),
            linhas.len()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("cria dir");
        let p = dir.join("ejabberd.log");
        std::fs::write(&p, linhas.join("\n")).expect("escreve o log");
        p
    }

    #[test]
    fn logs_do_arquivo_enumeram_de_um() {
        let p = arquivo_de_log(&["um", "dois", "três"]);
        let l = ler_logs_do_arquivo(&p);
        assert_eq!(l.len(), 3);
        assert_eq!((l[0].instante, l[0].texto.as_str()), (1, "um"));
        assert_eq!((l[1].instante, l[1].texto.as_str()), (2, "dois"));
        assert_eq!((l[2].instante, l[2].texto.as_str()), (3, "três"));
        let ausente = p.with_file_name("nao-existe.log");
        assert!(ler_logs_do_arquivo(&ausente).is_empty());
    }

    #[test]
    fn rabo_do_log_sao_as_cinco_ultimas_ao_contrario() {
        let p = arquivo_de_log(&["l1", "l2", "l3", "l4", "l5", "l6", "l7"]);
        assert_eq!(rabo_do_log(&p), "l7 | l6 | l5 | l4 | l3");
        let curto = arquivo_de_log(&["só", "duas"]);
        assert_eq!(rabo_do_log(&curto), "duas | só");
    }

    #[test]
    fn montagens_sao_o_diretorio_e_o_home_do_cookie() {
        let m = montagens(Path::new("/tmp/inst"));
        assert_eq!(m.len(), 2);
        assert_eq!(m[0].origem, PathBuf::from("/tmp/inst"));
        assert_eq!(m[0].destino, PathBuf::from("/tmp/inst"));
        assert!(!m[0].somente_leitura);
        assert_eq!(m[1].origem, PathBuf::from("/tmp/inst/home"));
        assert_eq!(m[1].destino, PathBuf::from("/var/lib/ejabberd"));
        assert!(!m[1].somente_leitura);
    }
}
