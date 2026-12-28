//! O harness do Cochicho (ticket #12): o cliente da
//! fábrica como sistema sob teste, dirigido pela
//! ponta nativa de bancada. O desenho mora em
//! `docs/cochicho.md`.
//!
//! O artefato é o `cochicho-core` da `main` do
//! `lumen/lauda` no commit pinado, construído na
//! árvore de cache da bancada junto da ponta
//! (`clientes/cochicho/ponta/`) — o mesmo desenho do
//! driver do Burburinho: clone `--local` da fonte,
//! checkout do commit exato, build com target no
//! cache, a árvore viva nunca tocada.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD as Base64;
use sha2::{Digest, Sha256};

/// O commit da `main` do Lauda sob teste: é nele que
/// o `cochicho-core` é a porta de transporte do
/// lauda#269 e o device OMEMO do lauda#270 (PR
/// lauda#282 mergeado; `cochicho-core/src/omemo/` na
/// main) — sem motor de aplicação além disso.
/// `E2E_COCHICHO_COMMIT` sobrepõe, como nos outros
/// drivers.
pub const COMMIT_PINADO: &str = "e822966e901e31bed95519e904ab4404f27c927f";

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

/// Localiza a fonte do Lauda: `E2E_LAUDA_SRC`, o
/// clone irmão do layout da fábrica, ou o caminho
/// conhecido da fábrica.
fn localizar_fonte() -> Result<PathBuf, String> {
    let mut candidatos: Vec<PathBuf> = Vec::new();
    if let Ok(d) = std::env::var("E2E_LAUDA_SRC") {
        candidatos.push(PathBuf::from(d));
    }
    candidatos.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .map(|p| p.join("lauda"))
            .unwrap_or_default(),
    );
    if let Ok(home) = std::env::var("HOME") {
        candidatos.push(PathBuf::from(home).join("workspace/gambi/lauda"));
    }
    for c in &candidatos {
        if c.join(".git").exists() {
            return Ok(c.clone());
        }
    }
    Err(format!(
        "fonte do lauda não localizada (candidatos: {candidatos:?}); defina E2E_LAUDA_SRC"
    ))
}

fn raiz_cache() -> Result<PathBuf, String> {
    let base = std::env::var("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|_| std::env::var("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .map_err(|_| "sem HOME nem XDG_CACHE_HOME".to_string())?;
    Ok(base.join("e2e-xmpp-federation").join("cochicho"))
}

/// A ponta é código **deste** instrumento: a chave do
/// cache carrega um hash da fonte dela, pra uma ponta
/// nova nunca reusar o binário da velha por engano.
fn hash_da_ponta() -> Result<String, String> {
    let raiz = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("clientes")
        .join("cochicho")
        .join("ponta");
    let mut sha = Sha256::new();
    let mut arquivos = vec![raiz.join("Cargo.toml"), raiz.join("src").join("main.rs")];
    arquivos.sort();
    for a in &arquivos {
        let bytes = fs::read(a).map_err(|e| format!("lendo a ponta em {}: {e}", a.display()))?;
        sha.update(&bytes);
    }
    Ok(format!("{:x}", sha.finalize())[..8].to_string())
}

fn copiar_ponta(destino: &Path) -> Result<(), String> {
    let raiz = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("clientes")
        .join("cochicho")
        .join("ponta");
    if destino.exists() {
        fs::remove_dir_all(destino).map_err(|e| format!("limpando a ponta antiga: {e}"))?;
    }
    fs::create_dir_all(destino.join("src")).map_err(|e| format!("criando a ponta: {e}"))?;
    fs::copy(raiz.join("Cargo.toml"), destino.join("Cargo.toml"))
        .map_err(|e| format!("copiando o Cargo.toml da ponta: {e}"))?;
    fs::copy(
        raiz.join("src").join("main.rs"),
        destino.join("src").join("main.rs"),
    )
    .map_err(|e| format!("copiando o main.rs da ponta: {e}"))?;
    Ok(())
}

pub struct Artefato {
    pub commit: String,
    pub binario: PathBuf,
}

/// A trava de preparo: arquivo de exclusão mútua
/// entre processos. Duas preparações simultâneas na
/// mesma árvore de construção se corrompem — a cópia
/// da ponta apaga a árvore enquanto o outro `cargo`
/// a lê (medido no #12: runner × teste em paralelo,
/// build morrendo com E0433 e binário some). Quem
/// espera confere o binário de novo ao entrar: o
/// trabalho pode já estar pronto.
struct TravaPreparo {
    caminho: PathBuf,
}

impl TravaPreparo {
    fn adquirir(raiz: &Path) -> Result<Self, String> {
        fs::create_dir_all(raiz).map_err(|e| format!("cache: {e}"))?;
        let caminho = raiz.join("preparo.lock");
        // Teto de espera generoso: um build frio sob
        // contenção passa de dez minutos nesta VM.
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

/// Prepara o artefato: clona a fonte pro cache (só
/// objetos commitados), faz checkout do commit
/// pinado, copia a ponta pra árvore de construção e
/// compila os dois juntos, reaproveitando o cache
/// por (commit, ponta). A preparação é serializada
/// entre processos pela [`TravaPreparo`].
pub fn preparar_artefato() -> Result<Artefato, String> {
    let fonte = localizar_fonte()?;
    let commit = std::env::var("E2E_COCHICHO_COMMIT")
        .ok()
        .filter(|c| !c.is_empty())
        .unwrap_or_else(|| COMMIT_PINADO.to_string());
    let chave = format!("{commit}-{}", hash_da_ponta()?);
    let raiz = raiz_cache()?;
    let cache = raiz.join(&chave);
    let binario = cache.join("target").join("debug").join("ponta-cochicho");
    if binario.exists() {
        return Ok(Artefato { commit, binario });
    }
    let _trava = TravaPreparo::adquirir(&raiz)?;
    // Segunda conferência, já com a trava: quem
    // esperou pode encontrar o trabalho pronto.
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
    let ponta = cache.join("ponta");
    copiar_ponta(&ponta)?;
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
    let saida = Command::new(&cargo)
        .args(["build", "--manifest-path"])
        .arg(ponta.join("Cargo.toml"))
        .env("CARGO_TARGET_DIR", cache.join("target"))
        .output()
        .map_err(|e| format!("construindo a ponta do commit {commit}: cargo build: {e}"))?;
    if !saida.status.success() {
        return Err(format!(
            "construindo a ponta do commit {commit}: cargo build saiu {}: {}",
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
            "build terminou sem a ponta em {}",
            binario.display()
        ));
    }
    Ok(Artefato { commit, binario })
}

/// Os dados da retomada SM: o que a sessão caída
/// deixa pra trás e a sessão nova apresenta no
/// `<resume/>` — o id da sessão, quantas stanzas ela
/// confirma ter recebido (h) e o JID completo dela.
pub struct RetomadaSm {
    pub previd: String,
    pub h: u32,
    pub jid_completo: String,
}

/// Um evento do fio como a ponta o devolve, já
/// classificado: a stanza crua em XML, a nonza de SM
/// tipada, a queda ou o prazo estourado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EventoPonta {
    Stanza(String),
    PedidoAck,
    Ack { h: u32 },
    Ativado { id: Option<String>, retomavel: bool },
    Retomado { h: u32 },
    Falhou,
    Caiu(String),
    Esgotado,
}

/// Uma sessão do Cochicho: o processo da ponta e o
/// protocolo de linhas com ele. A sessão que estourou
/// um prazo fica suja na ponta e é recusada daí em
/// diante — o roteiro a descarta, como o desenho da
/// ponta manda.
pub struct SessaoCochicho {
    filho: Child,
    entrada: ChildStdin,
    saida: BufReader<ChildStdout>,
    /// O JID completo que o bind devolveu (ou o da
    /// sessão retomada).
    pub jid_completo: String,
    arquivo_ca: PathBuf,
}

impl SessaoCochicho {
    fn nascer(artefato: &Artefato, comando: String) -> Result<SessaoCochicho, String> {
        let mut filho = Command::new(&artefato.binario)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|e| format!("subindo a ponta {}: {e}", artefato.binario.display()))?;
        let mut entrada = filho.stdin.take().ok_or("stdin da ponta ausente")?;
        let mut saida = BufReader::new(filho.stdout.take().ok_or("stdout da ponta ausente")?);
        writeln!(entrada, "{comando}").map_err(|e| format!("escrevendo na ponta: {e}"))?;
        entrada
            .flush()
            .map_err(|e| format!("escrevendo na ponta: {e}"))?;
        let resposta = ler_linha(&mut saida)?;
        let jid = resposta
            .strip_prefix("OK ")
            .ok_or_else(|| format!("a ponta recusou a conexão: {resposta}"))?
            .to_string();
        Ok(SessaoCochicho {
            filho,
            entrada,
            saida,
            jid_completo: jid,
            arquivo_ca: PathBuf::new(),
        })
    }

    /// Grava a CA da bancada num arquivo por sessão: é
    /// ele que a fábrica nativa da ponta lê no
    /// CONECTAR/RETOMAR.
    fn gravar_ca(ca_der: &[u8]) -> Result<PathBuf, String> {
        let n = CONTADOR.fetch_add(1, Ordering::SeqCst);
        let caminho =
            std::env::temp_dir().join(format!("e2e-cochicho-ca-{}-{n}.der", std::process::id()));
        fs::write(&caminho, ca_der).map_err(|e| format!("gravando a CA da sessão: {e}"))?;
        Ok(caminho)
    }

    /// Conecta uma sessão nova: o `conectar` do
    /// transporte do Cochicho — framing, SASL SCRAM,
    /// bind — contra o endpoint `wss` dado.
    pub fn conectar(
        artefato: &Artefato,
        jid: &str,
        senha: &str,
        endpoint: &str,
        recurso: &str,
        ca_der: &[u8],
    ) -> Result<SessaoCochicho, String> {
        let ca = Self::gravar_ca(ca_der)?;
        let comando = format!(
            "CONECTAR {jid} {} {endpoint} {recurso} {}",
            Base64.encode(senha),
            ca.display()
        );
        let mut s = Self::nascer(artefato, comando)?;
        s.arquivo_ca = ca;
        Ok(s)
    }

    /// Retoma a sessão SM caída: um processo novo, um
    /// transporte novo, o handshake de `<resume/>`
    /// executado pelo `conectar` do transporte.
    pub fn retomar(
        artefato: &Artefato,
        jid: &str,
        senha: &str,
        endpoint: &str,
        ca_der: &[u8],
        retomada: &RetomadaSm,
    ) -> Result<SessaoCochicho, String> {
        let ca = Self::gravar_ca(ca_der)?;
        let comando = format!(
            "RETOMAR {jid} {} {endpoint} {} {} {} {}",
            Base64.encode(senha),
            ca.display(),
            retomada.previd,
            retomada.h,
            retomada.jid_completo
        );
        let mut s = Self::nascer(artefato, comando)?;
        s.arquivo_ca = ca;
        Ok(s)
    }

    fn comando(&mut self, linha: &str) -> Result<String, String> {
        writeln!(self.entrada, "{linha}").map_err(|e| format!("escrevendo na ponta: {e}"))?;
        self.entrada
            .flush()
            .map_err(|e| format!("escrevendo na ponta: {e}"))?;
        ler_linha(&mut self.saida)
    }

    /// Envia uma stanza pelo transporte do Cochicho.
    pub fn enviar(&mut self, xml: &str) -> Result<(), String> {
        let r = self.comando(&format!("ENVIAR {}", Base64.encode(xml)))?;
        if r == "OK" {
            Ok(())
        } else {
            Err(format!("enviar recusado: {r}"))
        }
    }

    /// O próximo evento do fio, com prazo: o estouro
    /// volta como `EventoPonta::Esgotado`, não como
    /// erro — silêncio dentro da janela é observação,
    /// e quem decide o que ele significa é o roteiro.
    pub fn proximo(&mut self, prazo: Duration) -> Result<EventoPonta, String> {
        let r = self.comando(&format!("PROXIMO {}", prazo.as_millis()))?;
        match r.as_str() {
            "ESGOTADO" => Ok(EventoPonta::Esgotado),
            _ if r.starts_with("STANZA ") => {
                let xml = Base64
                    .decode(&r["STANZA ".len()..])
                    .map_err(|e| format!("stanza fora de base64: {e}"))?;
                String::from_utf8(xml)
                    .map(EventoPonta::Stanza)
                    .map_err(|e| format!("stanza fora de UTF-8: {e}"))
            }
            "NONZA r" => Ok(EventoPonta::PedidoAck),
            _ if r.starts_with("NONZA a ") => {
                let h = r["NONZA a ".len()..]
                    .parse()
                    .map_err(|_| format!("nonza a sem h: {r}"))?;
                Ok(EventoPonta::Ack { h })
            }
            _ if r.starts_with("NONZA enabled ") => {
                let resto = &r["NONZA enabled ".len()..];
                let (id, retomavel) = resto
                    .rsplit_once(' ')
                    .ok_or_else(|| format!("nonza enabled malformada: {r}"))?;
                Ok(EventoPonta::Ativado {
                    id: (id != "-").then(|| id.to_string()),
                    retomavel: retomavel == "true",
                })
            }
            _ if r.starts_with("NONZA resumed ") => {
                let h = r["NONZA resumed ".len()..]
                    .parse()
                    .map_err(|_| format!("nonza resumed sem h: {r}"))?;
                Ok(EventoPonta::Retomado { h })
            }
            "NONZA failed" => Ok(EventoPonta::Falhou),
            _ if r.starts_with("CAIU ") => Ok(EventoPonta::Caiu(r["CAIU ".len()..].to_string())),
            _ => Err(format!("resposta inesperada da ponta: {r}")),
        }
    }

    /// Espera uma stanza que satisfaça o predicado,
    /// descartando o resto do fio (presenças e nonzas
    /// que não são o alvo). Prazo por espera.
    pub fn esperar_stanza(
        &mut self,
        predicado: impl Fn(&str) -> bool,
        prazo: Duration,
    ) -> Result<String, String> {
        let limite = Instant::now() + prazo;
        loop {
            let restante = limite.saturating_duration_since(Instant::now());
            if restante.is_zero() {
                return Err("prazo esgotado esperando a stanza".to_string());
            }
            match self.proximo(restante)? {
                EventoPonta::Stanza(xml) if predicado(&xml) => return Ok(xml),
                EventoPonta::Stanza(_) => {}
                EventoPonta::Caiu(e) => return Err(format!("o fio caiu: {e}")),
                EventoPonta::Esgotado => {
                    return Err("prazo esgotado esperando a stanza".to_string());
                }
                _ => {}
            }
        }
    }

    /// Abre o device OMEMO da conta desta sessão na
    /// ponta (ticket #57) e devolve o id de device
    /// que o núcleo gerou.
    pub fn omemo_iniciar(&mut self) -> Result<u32, String> {
        let r = self.comando("OMEMO_INICIAR")?;
        r.strip_prefix("OK ")
            .and_then(|id| id.parse().ok())
            .ok_or_else(|| format!("iniciar o device recusado: {r}"))
    }

    /// Publica a devicelist e o bundle próprios via
    /// PEP pela ponta. Devolve os modos dos dois
    /// publishes (`com-opcoes` ou
    /// `sem-opcoes-apos-<condição>`), pra evidência
    /// nomear o caminho que o fio tomou.
    pub fn omemo_publicar(&mut self) -> Result<(String, String), String> {
        let r = self.comando("OMEMO_PUBLICAR")?;
        let mut partes = r
            .strip_prefix("OK ")
            .ok_or_else(|| format!("publicar recusado: {r}"))?
            .split_whitespace();
        let devicelist = partes.next().unwrap_or_default().to_string();
        let bundle = partes.next().unwrap_or_default().to_string();
        if devicelist.is_empty() || bundle.is_empty() {
            return Err(format!("resposta de publicar malformada: {r}"));
        }
        Ok((devicelist, bundle))
    }

    /// Lê a devicelist e os bundles de um contato
    /// pelo PEP e registra no device da ponta,
    /// abrindo as sessões. Devolve (ids conhecidos,
    /// ids que ficaram sem sessão).
    pub fn omemo_ler(&mut self, contato: &str) -> Result<(Vec<u32>, Vec<u32>), String> {
        let r = self.comando(&format!("OMEMO_LER {contato}"))?;
        let corpo = r
            .strip_prefix("OK ")
            .ok_or_else(|| format!("ler o contato recusado: {r}"))?;
        let mut partes = corpo.split_whitespace();
        let ids = decodificar_csv(partes.next().unwrap_or("-"));
        let sem = decodificar_csv(partes.next().unwrap_or("-"));
        Ok((ids, sem))
    }

    /// Cifra um texto pra conta dada no device da
    /// ponta. Devolve a stanza `<message>` cifrada
    /// (que NÃO foi ao fio — quem envia é o roteiro)
    /// e os ids de device do contato que receberam
    /// chave, pela cobertura do núcleo.
    pub fn omemo_cifrar(
        &mut self,
        para: &str,
        id_mensagem: &str,
        texto: &str,
    ) -> Result<(String, Vec<u32>), String> {
        let r = self.comando(&format!(
            "OMEMO_CIFRAR {para} {id_mensagem} {}",
            Base64.encode(texto)
        ))?;
        let corpo = r
            .strip_prefix("OK ")
            .ok_or_else(|| format!("cifrar recusado: {r}"))?;
        let mut partes = corpo.split_whitespace();
        let stanza_b64 = partes.next().unwrap_or_default();
        let stanza = Base64
            .decode(stanza_b64)
            .map_err(|e| format!("stanza cifrada fora de base64: {e}"))?;
        let stanza =
            String::from_utf8(stanza).map_err(|e| format!("stanza cifrada fora de UTF-8: {e}"))?;
        let contato = decodificar_csv(partes.next().unwrap_or("-"));
        Ok((stanza, contato))
    }

    /// Decifra uma stanza recebida no device da
    /// ponta e devolve o texto em claro; a recusa do
    /// núcleo volta com o estágio nomeado dele.
    pub fn omemo_decifrar(&mut self, de: &str, xml: &str) -> Result<String, String> {
        let r = self.comando(&format!("OMEMO_DECIFRAR {de} {}", Base64.encode(xml)))?;
        let corpo = r
            .strip_prefix("OK ")
            .ok_or_else(|| format!("decifrar recusado: {r}"))?;
        let bytes = Base64
            .decode(corpo)
            .map_err(|e| format!("texto decifrado fora de base64: {e}"))?;
        String::from_utf8(bytes).map_err(|e| format!("texto decifrado fora de UTF-8: {e}"))
    }

    /// Fecha com o `<close/>` da RFC 7395 pelo
    /// transporte. Melhor esforço: quem prova a
    /// desmontagem é o `encerrar`.
    pub fn fechar(&mut self) {
        let _ = self.comando("FECHAR");
    }

    /// Derruba o transporte sem adeus: o soquete cai
    /// sem `<close/>`, como uma rede que some — é a
    /// queda que a retomada SM mede.
    pub fn derrubar(&mut self) -> Result<(), String> {
        let r = self.comando("DERRUBAR")?;
        if r == "OK" {
            Ok(())
        } else {
            Err(format!("derrubar recusado: {r}"))
        }
    }

    /// Encerra a sessão: manda SAIR, espera a morte do
    /// processo no prazo e força se preciso. Devolve o
    /// fato conferido — o processo está ausente.
    pub fn encerrar(mut self) -> bool {
        let _ = writeln!(self.entrada, "SAIR");
        let _ = self.entrada.flush();
        let limite = Instant::now() + Duration::from_secs(3);
        let ausente = loop {
            match self.filho.try_wait() {
                Ok(Some(_)) => break true,
                Ok(None) if Instant::now() < limite => {
                    std::thread::sleep(Duration::from_millis(50));
                }
                _ => {
                    let _ = self.filho.kill();
                    let _ = self.filho.wait();
                    break true;
                }
            }
        };
        if !self.arquivo_ca.as_os_str().is_empty() {
            let _ = fs::remove_file(&self.arquivo_ca);
        }
        ausente
    }
}

/// A lista de ids que a ponta devolve em CSV, com
/// `-` pra vazia.
fn decodificar_csv(texto: &str) -> Vec<u32> {
    if texto == "-" {
        return Vec::new();
    }
    texto.split(',').filter_map(|p| p.parse().ok()).collect()
}

fn ler_linha(saida: &mut BufReader<ChildStdout>) -> Result<String, String> {
    let mut linha = String::new();
    let n = saida
        .read_line(&mut linha)
        .map_err(|e| format!("lendo a ponta: {e}"))?;
    if n == 0 {
        return Err("a ponta morreu sem responder".to_string());
    }
    Ok(linha.trim_end().to_string())
}

impl Drop for SessaoCochicho {
    fn drop(&mut self) {
        // Sessão esquecida não vira processo órfão: a
        // desmontagem da rodada é explícita, isto é só
        // a rede de segurança do caminho de erro.
        let _ = self.filho.kill();
        let _ = self.filho.wait();
        if !self.arquivo_ca.as_os_str().is_empty() {
            let _ = fs::remove_file(&self.arquivo_ca);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::comando_texto;

    // O mutante que devolve Ok("") sem executar nada
    // escapou dos testes de integração: com o cache
    // do artefato quente, preparar_artefato não chama
    // comando nenhum. Estes testes chamam a função
    // direto — o stub morre aqui.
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
}
