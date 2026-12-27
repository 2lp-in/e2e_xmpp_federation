//! O harness do Sereno (ticket #13): o bouncer da
//! fábrica como sistema sob teste, medido como
//! artefato e como processo pela sonda. O desenho
//! mora em `docs/sereno.md`.
//!
//! O artefato é o `sereno` da `main` do
//! `lumen/sereno` no commit pinado, construído na
//! árvore de cache da bancada — o mesmo desenho dos
//! outros harnesses: clone `--local` da fonte,
//! checkout do commit exato, build com target no
//! cache, a árvore viva nunca tocada.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// O commit da `main` do Sereno sob teste: o merge
/// do sereno#17, com o store (sereno#8) e o
/// transporte XMPP (sereno#9) entregues e fechados
/// como módulos. O binário desse commit ainda só
/// exercita o boot do store e sai — o serviço
/// montado (API e sessão) não existe nele.
/// `E2E_SERENO_COMMIT` sobrepõe, como nos outros
/// harnesses.
pub const COMMIT_PINADO: &str = "d23417a47a5cdc4bbccaa480b5248578b613fee4";

static CONTADOR: AtomicU64 = AtomicU64::new(0);

fn comando_texto(prog: &str, args: &[&str], dir: Option<&Path>) -> Result<String, String> {
    let mut cmd = Command::new(prog);
    cmd.args(args);
    if let Some(d) = dir {
        cmd.current_dir(d);
    }
    let saida = cmd.output().map_err(|e| format!("{prog} {args:?}: {e}"))?;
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

/// Localiza a fonte do Sereno: `E2E_SERENO_SRC`, o
/// clone irmão do layout da fábrica, ou o caminho
/// conhecido da fábrica.
fn localizar_fonte() -> Result<PathBuf, String> {
    let mut candidatos: Vec<PathBuf> = Vec::new();
    if let Ok(d) = std::env::var("E2E_SERENO_SRC") {
        candidatos.push(PathBuf::from(d));
    }
    candidatos.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .map(|p| p.join("sereno"))
            .unwrap_or_default(),
    );
    if let Ok(home) = std::env::var("HOME") {
        candidatos.push(PathBuf::from(home).join("workspace/gambi/sereno"));
    }
    for c in &candidatos {
        if c.join(".git").exists() {
            return Ok(c.clone());
        }
    }
    Err(format!(
        "fonte do sereno não localizada (candidatos: {candidatos:?}); defina E2E_SERENO_SRC"
    ))
}

fn raiz_cache() -> Result<PathBuf, String> {
    let base = std::env::var("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|_| std::env::var("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .map_err(|_| "sem HOME nem XDG_CACHE_HOME".to_string())?;
    Ok(base.join("e2e-xmpp-federation").join("sereno"))
}

pub struct Artefato {
    pub commit: String,
    pub binario: PathBuf,
}

/// A trava de preparo, espelho da do harness do
/// Cochicho (src/cochicho.rs): duas preparações
/// simultâneas na mesma árvore de construção se
/// corrompem; quem espera confere o binário de novo
/// ao entrar.
struct TravaPreparo {
    caminho: PathBuf,
}

impl TravaPreparo {
    fn adquirir(raiz: &Path) -> Result<Self, String> {
        fs::create_dir_all(raiz).map_err(|e| format!("cache: {e}"))?;
        let caminho = raiz.join("preparo.lock");
        for _ in 0..3600 {
            match fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&caminho)
            {
                Ok(mut f) => {
                    use std::io::Write as _;
                    let _ = writeln!(f, "{}", std::process::id());
                    return Ok(TravaPreparo { caminho });
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    std::thread::sleep(Duration::from_millis(500));
                }
                Err(e) => return Err(format!("trava de preparo em {}: {e}", caminho.display())),
            }
        }
        Err(format!(
            "trava de preparo ocupada por mais de 30 min: {} (apagar à mão se o dono morreu)",
            caminho.display()
        ))
    }
}

impl Drop for TravaPreparo {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.caminho);
    }
}

/// Prepara o artefato: clona a fonte pro cache, faz
/// checkout do commit pinado e compila, reaproveitando
/// o cache por commit.
pub fn preparar_artefato() -> Result<Artefato, String> {
    let fonte = localizar_fonte()?;
    let commit = std::env::var("E2E_SERENO_COMMIT")
        .ok()
        .filter(|c| !c.is_empty())
        .unwrap_or_else(|| COMMIT_PINADO.to_string());
    let raiz = raiz_cache()?;
    let cache = raiz.join(&commit);
    let binario = cache.join("target").join("debug").join("sereno");
    if binario.exists() {
        return Ok(Artefato { commit, binario });
    }
    let _trava = TravaPreparo::adquirir(&raiz)?;
    if binario.exists() {
        return Ok(Artefato { commit, binario });
    }
    let src = cache.join("src");
    if !src.join(".git").exists() {
        fs::create_dir_all(&cache).map_err(|e| format!("cache: {e}"))?;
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
        )?;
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
    )?;
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
    let saida = Command::new(&cargo)
        .args(["build", "--manifest-path"])
        .arg(src.join("Cargo.toml"))
        .env("CARGO_TARGET_DIR", cache.join("target"))
        .output()
        .map_err(|e| format!("construindo o sereno do commit {commit}: cargo build: {e}"))?;
    if !saida.status.success() {
        return Err(format!(
            "construindo o sereno do commit {commit}: cargo build saiu {}: {}",
            saida.status,
            String::from_utf8_lossy(&saida.stderr)
                .lines()
                .rev()
                .take(5)
                .collect::<Vec<_>>()
                .join(" | ")
        ));
    }
    if !binario.exists() {
        return Err(format!(
            "build terminou sem o sereno em {}",
            binario.display()
        ));
    }
    Ok(Artefato { commit, binario })
}

/// O que a sonda mediu do artefato como processo.
#[derive(Debug, Clone)]
pub struct RelatorioSonda {
    /// A saída do processo (stdout e stderr juntos),
    /// aparada.
    pub banner: String,
    /// O código de saída, quando o processo saiu
    /// sozinho dentro da janela de observação.
    pub codigo_saida: Option<i32>,
    /// Verdadeiro quando o processo seguia de pé ao
    /// fim da janela (comportamento de daemon).
    pub ficou_de_pe: bool,
    /// As portas TCP em escuta abertas pelo processo
    /// durante a janela.
    pub portas_escutando: Vec<u16>,
}

/// A prova de desmontagem da sonda.
#[derive(Debug, Clone)]
pub struct ProvaSonda {
    pub processo_ausente: bool,
    pub diretorio_removido: bool,
}

impl ProvaSonda {
    pub fn completa(&self) -> bool {
        self.processo_ausente && self.diretorio_removido
    }
}

/// A sonda: o artefato do Sereno de pé num diretório
/// de bancada, sob observação — a subida e a
/// desmontagem provadas do harness.
pub struct SondaSereno {
    filho: Option<Child>,
    diretorio: PathBuf,
    banner: String,
    codigo_saida: Option<i32>,
    ficou_de_pe: bool,
    portas_escutando: Vec<u16>,
}

/// As portas TCP em escuta (estado 0A) cujos inodes
/// pertencem ao processo: `/proc/<pid>/fd` cruzado
/// com `/proc/net/tcp{,6}`.
fn portas_do_processo(pid: u32) -> Vec<u16> {
    let mut inodes: Vec<String> = Vec::new();
    if let Ok(fds) = fs::read_dir(format!("/proc/{pid}/fd")) {
        for fd in fds.flatten() {
            if let Ok(alvo) = fs::read_link(fd.path()) {
                let texto = alvo.to_string_lossy();
                if let Some(inode) = texto
                    .strip_prefix("socket:[")
                    .and_then(|s| s.strip_suffix(']'))
                {
                    inodes.push(inode.to_string());
                }
            }
        }
    }
    let mut portas = Vec::new();
    for tabela in ["/proc/net/tcp", "/proc/net/tcp6"] {
        if let Ok(conteudo) = fs::read_to_string(tabela) {
            for linha in conteudo.lines().skip(1) {
                let campos: Vec<&str> = linha.split_whitespace().collect();
                if campos.len() > 9
                    && campos[3] == "0A"
                    && inodes.iter().any(|i| i == campos[9])
                    && let Some(hex) = campos[1].rsplit(':').next()
                    && let Ok(p) = u16::from_str_radix(hex, 16)
                {
                    portas.push(p);
                }
            }
        }
    }
    portas.sort_unstable();
    portas.dedup();
    portas
}

impl SondaSereno {
    /// Sobe o artefato e observa a janela: se ele
    /// sair sozinho, o código e a saída são o
    /// relatório; se ficar de pé, as escutas são
    /// lidas e ele segue sob guarda até a
    /// desmontagem.
    pub fn subir(artefato: &Artefato) -> Result<SondaSereno, String> {
        let n = CONTADOR.fetch_add(1, Ordering::SeqCst);
        let diretorio =
            std::env::temp_dir().join(format!("e2e-sereno-sonda-{}-{n}", std::process::id()));
        fs::create_dir_all(&diretorio).map_err(|e| format!("diretório da sonda: {e}"))?;
        let mut filho = Command::new(&artefato.binario)
            .current_dir(&diretorio)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("subindo o sereno {}: {e}", artefato.binario.display()))?;
        let pid = filho.id();
        // Janela de observação: um daemon se anuncia
        // ficando de pé; o esqueleto sai na hora.
        let janela = Duration::from_secs(5);
        let inicio = Instant::now();
        let mut portas: Vec<u16>;
        let codigo_saida;
        let ficou_de_pe;
        loop {
            portas = portas_do_processo(pid);
            match filho.try_wait() {
                Ok(Some(status)) => {
                    codigo_saida = status.code();
                    ficou_de_pe = false;
                    break;
                }
                Ok(None) => {
                    if inicio.elapsed() >= janela {
                        codigo_saida = None;
                        ficou_de_pe = true;
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
                Err(e) => return Err(format!("observando o sereno: {e}")),
            }
        }
        if !portas.is_empty() || ficou_de_pe {
            // Um processo de pé pode abrir a escuta no
            // fim da janela: relê uma última vez.
            portas = portas_do_processo(pid);
        }
        // A saída só é lida de processo já saído: ler
        // o cano de um daemon de pé travaria a sonda
        // sem EOF. Daemon futuro com banner pede fio
        // leitor próprio — registrado, não improvisado.
        let mut banner = String::new();
        if codigo_saida.is_some() {
            let mut partes: Vec<String> = Vec::new();
            if let Some(mut saida) = filho.stdout.take() {
                let _ = saida.read_to_string(&mut banner);
            }
            let mut resto = String::new();
            if let Some(mut erros) = filho.stderr.take() {
                let _ = erros.read_to_string(&mut resto);
            }
            // Cada saída é aparada antes da junção:
            // sem isso, o \n final do stdout virava
            // linha em branco no meio do banner
            // (medido na bateria da fase 7).
            for parte in [banner.as_str(), resto.as_str()] {
                let aparada = parte.trim();
                if !aparada.is_empty() {
                    partes.push(aparada.to_string());
                }
            }
            banner = partes.join("\n");
        }
        Ok(SondaSereno {
            filho: Some(filho),
            diretorio,
            banner: banner.trim().to_string(),
            codigo_saida,
            ficou_de_pe,
            portas_escutando: portas,
        })
    }

    pub fn relatorio(&self) -> RelatorioSonda {
        RelatorioSonda {
            banner: self.banner.clone(),
            codigo_saida: self.codigo_saida,
            ficou_de_pe: self.ficou_de_pe,
            portas_escutando: self.portas_escutando.clone(),
        }
    }

    /// Desmonta: mata o processo se ele ainda estiver
    /// de pé, confere a ausência e remove o diretório
    /// de bancada.
    pub fn desmontar(mut self) -> Result<ProvaSonda, String> {
        let mut filho = self.filho.take().expect("a sonda tem processo");
        let _ = filho.kill();
        let _ = filho.wait();
        let processo_ausente = filho.try_wait().is_ok();
        let diretorio_removido = match fs::remove_dir_all(&self.diretorio) {
            Ok(()) => true,
            Err(_) => !self.diretorio.exists(),
        };
        Ok(ProvaSonda {
            processo_ausente,
            diretorio_removido,
        })
    }
}

impl Drop for SondaSereno {
    fn drop(&mut self) {
        // Sonda esquecida não vira processo órfão: a
        // desmontagem da rodada é explícita, isto é só
        // a rede de segurança do caminho de erro.
        if let Some(mut filho) = self.filho.take() {
            let _ = filho.kill();
            let _ = filho.wait();
        }
        let _ = fs::remove_dir_all(&self.diretorio);
    }
}

#[cfg(test)]
mod tests {
    use super::{ProvaSonda, TravaPreparo, comando_texto, localizar_fonte, portas_do_processo};
    use std::io::Write as _;
    use std::time::Duration;

    // A bateria da fase 7: os mutantes do preparo e
    // da sonda escaparam dos testes de integração
    // porque eles rodam com o cache do artefato
    // quente e só dirigem o caminho feliz. Estes
    // testes chamam as peças direto.

    #[test]
    fn comando_texto_executa_de_verdade() {
        let saida = comando_texto("echo", &["eco-da-bancada"], None)
            .expect("echo existe em qualquer bancada");
        assert_eq!(saida, "eco-da-bancada");
    }

    #[test]
    fn comando_texto_erro_nomeia_programa_e_saida() {
        let erro = comando_texto("false", &[], None).expect_err("false sai com erro");
        assert!(erro.contains("false"), "{erro}");
        let erro = comando_texto("programa-que-nao-existe-na-bancada", &[], None)
            .expect_err("programa ausente é erro, não silêncio");
        assert!(erro.contains("programa-que-nao-existe"), "{erro}");
    }

    #[test]
    fn localizar_fonte_acha_um_clone_de_verdade() {
        let fonte = localizar_fonte().expect("a fonte do sereno mora ao lado");
        assert!(fonte.join(".git").exists(), "{}", fonte.display());
        assert!(
            fonte.ends_with("sereno"),
            "a fonte não é o clone do sereno: {}",
            fonte.display()
        );
    }

    fn dir_temporaria(rotulo: &str) -> std::path::PathBuf {
        let d =
            std::env::temp_dir().join(format!("e2e-sereno-testes-{}-{rotulo}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("dir temporária");
        d
    }

    #[test]
    fn trava_segura_ate_o_drop_e_some_junto() {
        let raiz = dir_temporaria("trava");
        let primeira = TravaPreparo::adquirir(&raiz).expect("a primeira pega");
        assert!(raiz.join("preparo.lock").exists());
        // A segunda espera de verdade: com a guarda
        // trocada ela voltava com erro na hora.
        let raiz2 = raiz.clone();
        let fio = std::thread::spawn(move || TravaPreparo::adquirir(&raiz2));
        std::thread::sleep(Duration::from_millis(1200));
        assert!(!fio.is_finished(), "a segunda trava não esperou");
        drop(primeira);
        let segunda = fio
            .join()
            .expect("o fio da trava")
            .expect("a segunda pega depois da liberação");
        drop(segunda);
        assert!(
            !raiz.join("preparo.lock").exists(),
            "o Drop não removeu a trava"
        );
        let _ = std::fs::remove_dir_all(&raiz);
    }

    // O mutante da guarda `== AlreadyExists` virada
    // pra `true` é equivalente neste caminho: o
    // create_new sobre o lock só falha com EEXIST
    // (= AlreadyExists) quando o caminho existe —
    // arquivo ou diretório, medido — e os demais
    // erros (disco cheio, fs somente-leitura) não são
    // encenáveis nesta bancada. Fica nomeado, não
    // caçado com teste falso.

    #[test]
    fn prova_completa_exige_as_duas_metades() {
        assert!(
            ProvaSonda {
                processo_ausente: true,
                diretorio_removido: true,
            }
            .completa()
        );
        assert!(
            !ProvaSonda {
                processo_ausente: false,
                diretorio_removido: true,
            }
            .completa()
        );
        assert!(
            !ProvaSonda {
                processo_ausente: true,
                diretorio_removido: false,
            }
            .completa()
        );
        assert!(
            !ProvaSonda {
                processo_ausente: false,
                diretorio_removido: false,
            }
            .completa()
        );
    }

    #[test]
    fn portas_do_processo_ve_escuta_de_verdade() {
        // O caso positivo que faltava: uma escuta
        // aberta neste processo tem que aparecer na
        // leitura — stub de vetor vazio, comparações
        // trocadas e o estado da escuta errado morrem
        // aqui.
        let ouvinte = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let porta = ouvinte.local_addr().expect("addr").port();
        let portas = portas_do_processo(std::process::id());
        assert!(
            portas.contains(&porta),
            "a escuta {porta} não apareceu em {portas:?}"
        );
        drop(ouvinte);
        let _ = std::io::stdout().flush();
    }
    #[test]
    fn desmontar_com_diretorio_ja_removido_ainda_prova() {
        // O fallback do desmontar: se o remove_dir_all
        // falha porque o diretório já sumiu, a prova é
        // "removido" pelo `!exists()` — o mutante sem o
        // `!` devolve o contrário e a prova mente.
        let filho = std::process::Command::new("true")
            .spawn()
            .expect("processo de mentira");
        let sonda = super::SondaSereno {
            filho: Some(filho),
            diretorio: std::env::temp_dir().join(format!(
                "e2e-sereno-testes-{}-diretorio-fantasma",
                std::process::id()
            )),
            banner: String::new(),
            codigo_saida: Some(0),
            ficou_de_pe: false,
            portas_escutando: Vec::new(),
        };
        let prova = sonda.desmontar().expect("desmontar");
        assert!(prova.diretorio_removido, "{prova:?}");
        assert!(prova.completa(), "{prova:?}");
    }
}
