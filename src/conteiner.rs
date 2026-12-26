//! O runtime de contêineres da bancada (ticket #39): a
//! passagem única dos drivers de servidor pro podman que
//! mora na home. O desenho mora em `docs/conteineres.md`.
//!
//! Toda chamada ao runtime tem prazo da bancada e pipes
//! drenados por leitores dedicados — a mesma disciplina
//! do `ctl()` do ticket #21: quem decide quanto uma
//! operação pode demorar é a bancada, e um processo que
//! não devolve os pipes não segura a rodada.
//!
//! Não há `exec` neste módulo de propósito: entrar em
//! contêiner alheio pede `setns`, e a `setns` é recusada
//! pelo ambiente desta VM (EPERM medido). Operação
//! dentro da instância é um contêiner descartável novo,
//! com as mesmas montagens — nasce, faz e morre.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// O prazo padrão de uma chamada ao runtime. Subir um
/// contêiner vfs copia a rootfs; o prazo é folgado sem
/// ser espera eterna.
pub const PRAZO_PADRAO: Duration = Duration::from_secs(120);

/// O binário do runtime da bancada: o wrapper
/// `~/.local/bin/podman-bancada` da instalação
/// persistente (a variável `E2E_PODMAN_BIN` sobrepõe o
/// caminho — é por ela que os testes deste módulo
/// apontam um runtime falso).
pub fn podman_bin() -> PathBuf {
    if let Some(p) = std::env::var_os("E2E_PODMAN_BIN") {
        return PathBuf::from(p);
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    home.join(".local").join("bin").join("podman-bancada")
}

/// Os argumentos de todo contêiner da bancada, num lugar
/// só: rede do host (o modelo de rede da bancada é
/// loopback por desenho), sem cgroups (o ambiente não
/// delega controladores e a bancada não contabiliza
/// recurso) e o `/proc` do host ligado no lugar do
/// `/proc` novo (o `/proc` do ambiente tem submontagens
/// travadas pela camada de fora, e montar um `proc` novo
/// sobre elas é recusado pelo kernel — medido no #39).
pub fn argumentos_base() -> Vec<String> {
    [
        "--network",
        "host",
        "--cgroups=disabled",
        "-v",
        "/proc:/proc:rw",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

/// Executa o runtime com prazo e devolve a saída
/// combinada; erro nomeado com a saída quando o processo
/// sai sem sucesso ou estoura o prazo.
pub fn executar(args: &[String], stdin: Option<&[u8]>, prazo: Duration) -> Result<String, String> {
    let mut cmd = Command::new(podman_bin());
    cmd.args(args).stdout(Stdio::piped()).stderr(Stdio::piped());
    if stdin.is_some() {
        cmd.stdin(Stdio::piped());
    } else {
        cmd.stdin(Stdio::null());
    }
    let mut filho = cmd.spawn().map_err(|e| format!("podman {args:?}: {e}"))?;

    if let (Some(entrada), Some(mut cano)) = (stdin, filho.stdin.take()) {
        let entrada = entrada.to_vec();
        std::thread::spawn(move || {
            let _ = cano.write_all(&entrada);
        });
    }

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

    let limite = Instant::now() + prazo;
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
                    "podman {args:?} excedeu o prazo de {}s da bancada e foi encerrado",
                    prazo.as_secs()
                ));
            }
            Err(e) => return Err(format!("podman {args:?}: {e}")),
        }
    };

    let mut texto = String::new();
    for _ in 0..2 {
        match rx.recv_timeout(Duration::from_secs(2)) {
            Ok(v) => texto.push_str(&String::from_utf8_lossy(&v)),
            Err(_) => break,
        }
    }
    if status.success() {
        Ok(texto.trim().to_string())
    } else {
        Err(format!("podman {args:?} saiu {status}: {}", texto.trim()))
    }
}

/// Uma montagem da instância: o caminho do host entra no
/// contêiner — na bancada, sempre no mesmo caminho
/// absoluto que tem no host, pra configuração gerada não
/// precisar de tradução.
pub struct Montagem {
    pub origem: PathBuf,
    pub destino: PathBuf,
    pub somente_leitura: bool,
}

fn argumentos_montagens(montagens: &[Montagem]) -> Vec<String> {
    let mut v = Vec::new();
    for m in montagens {
        let mut spec = format!("{}:{}", m.origem.display(), m.destino.display());
        if m.somente_leitura {
            spec.push_str(":ro");
        }
        v.push("-v".to_string());
        v.push(spec);
    }
    v
}

/// Sobe um contêiner destacado com nome próprio e
/// devolve o id dele. O processo principal do contêiner
/// é o servidor da instância.
pub fn subir_destacado(
    nome: &str,
    imagem: &str,
    montagens: &[Montagem],
    ambiente: &[(&str, &Path)],
    comando: &[String],
) -> Result<String, String> {
    let mut args: Vec<String> = vec!["run".into(), "-d".into(), "--name".into(), nome.into()];
    args.extend(argumentos_base());
    args.extend(argumentos_montagens(montagens));
    for (chave, valor) in ambiente {
        args.push("-e".into());
        args.push(format!("{chave}={}", valor.display()));
    }
    args.push(imagem.into());
    args.extend(comando.iter().cloned());
    executar(&args, None, PRAZO_PADRAO)
}

/// Roda um contêiner descartável até o fim (a operação
/// dentro da instância: registrar conta, criar usuário)
/// e devolve a saída dele.
pub fn executar_descartavel(
    imagem: &str,
    montagens: &[Montagem],
    ambiente: &[(&str, &Path)],
    comando: &[String],
    stdin: Option<&[u8]>,
) -> Result<String, String> {
    let mut args: Vec<String> = vec!["run".into(), "--rm".into()];
    if stdin.is_some() {
        args.push("-i".into());
    }
    args.extend(argumentos_base());
    args.extend(argumentos_montagens(montagens));
    for (chave, valor) in ambiente {
        args.push("-e".into());
        args.push(format!("{chave}={}", valor.display()));
    }
    args.push(imagem.into());
    args.extend(comando.iter().cloned());
    executar(&args, stdin, PRAZO_PADRAO)
}

/// Para e remove o contêiner, sem cobrar sucesso de
/// nenhum dos dois: desmontar é melhor esforço sobre um
/// fato que a prova confere depois (`existe`).
pub fn parar_remover(nome: &str) {
    let _ = executar(
        &["stop".into(), "-t".into(), "2".into(), nome.into()],
        None,
        Duration::from_secs(30),
    );
    let _ = executar(
        &["rm".into(), "-f".into(), nome.into()],
        None,
        Duration::from_secs(30),
    );
}

/// O contêiner existe? Fato conferido pelo runtime, não
/// presumido: `container exists` sai 0 ou 1, e qualquer
/// outra saída é erro de comunicação, devolvido como
/// erro — nunca como ausência.
pub fn existe(nome: &str) -> Result<bool, String> {
    match executar(
        &["container".into(), "exists".into(), nome.into()],
        None,
        Duration::from_secs(30),
    ) {
        Ok(_) => Ok(true),
        Err(e) if e.contains("saiu exit status: 1") || e.contains("saiu 1") => Ok(false),
        Err(e) => Err(e),
    }
}

/// O rótulo de uma imagem, ou `None` se a imagem ou o
/// rótulo não existem. É assim que o driver confere o
/// artefato pinado dentro da imagem (fail fast). A
/// existência é conferida pelo subcomando próprio
/// (`image exists`, sai 0 ou 1): o texto do erro do
/// `inspect` muda entre versões do podman ("no such
/// image", "image not known") e texto não é contrato.
pub fn rotulo_imagem(imagem: &str, rotulo: &str) -> Result<Option<String>, String> {
    let existe = match executar(
        &["image".into(), "exists".into(), imagem.into()],
        None,
        Duration::from_secs(30),
    ) {
        Ok(_) => true,
        Err(e) if e.contains("saiu exit status: 1") => false,
        Err(e) => return Err(e),
    };
    if !existe {
        return Ok(None);
    }
    let formato = format!("{{{{index .Labels \"{rotulo}\"}}}}");
    let texto = executar(
        &[
            "image".into(),
            "inspect".into(),
            "--format".into(),
            formato,
            imagem.into(),
        ],
        None,
        Duration::from_secs(30),
    )?;
    let texto = texto.trim().to_string();
    if texto.is_empty() || texto == "<no value>" {
        Ok(None)
    } else {
        Ok(Some(texto))
    }
}

/// Garante a imagem do Burburinho de um commit: se a
/// imagem etiquetada pelo commit já está no storage,
/// devolve o nome dela; senão monta a rootfs mínima do
/// artefato (o binário e a closure de bibliotecas dele,
/// pelo `ldd`) e importa. A imagem é o artefato; o
/// contêiner é a instância.
pub fn garantir_imagem_burburinho(
    commit: &str,
    binario: &Path,
    sha256: &str,
    staging: &Path,
) -> Result<String, String> {
    let curto = &commit[..12.min(commit.len())];
    let imagem = format!("localhost/e2e-burburinho:{curto}");
    if let Some(etiqueta) = rotulo_imagem(&imagem, "org.e2e.commit")?
        && etiqueta == commit
    {
        return Ok(imagem);
    }

    let raiz = staging.join("rootfs");
    let _ = std::fs::remove_dir_all(&raiz);
    let destino_bin = raiz.join("usr/local/bin");
    std::fs::create_dir_all(&destino_bin)
        .map_err(|e| format!("imagem do burburinho: criar staging: {e}"))?;
    std::fs::copy(binario, destino_bin.join("burburinho"))
        .map_err(|e| format!("imagem do burburinho: copiar o binário: {e}"))?;

    // A closure de bibliotecas do binário, pelo ldd:
    // cada caminho resolvido entra na rootfs no mesmo
    // lugar. O binário só pede a glibc (libc, libm,
    // libgcc_s e o carregador) — se um dia pedir mais,
    // entra pela mesma passada, sem lista na mão.
    let saida = Command::new("ldd")
        .arg(binario)
        .output()
        .map_err(|e| format!("imagem do burburinho: ldd: {e}"))?;
    let texto = String::from_utf8_lossy(&saida.stdout);
    for token in texto.split_whitespace() {
        if token.starts_with('/') && token.contains(".so") {
            let lib = Path::new(token);
            let destino = raiz.join(lib.strip_prefix("/").unwrap_or(lib));
            if !destino.exists()
                && let Some(pai) = destino.parent()
            {
                std::fs::create_dir_all(pai)
                    .and_then(|_| std::fs::copy(lib, &destino))
                    .map_err(|e| format!("imagem do burburinho: copiar {token}: {e}"))?;
            }
        }
    }

    let tar = staging.join("rootfs.tar");
    let status = Command::new("tar")
        .arg("-C")
        .arg(&raiz)
        .arg("-cf")
        .arg(&tar)
        .arg(".")
        .status()
        .map_err(|e| format!("imagem do burburinho: tar: {e}"))?;
    if !status.success() {
        return Err(format!("imagem do burburinho: tar saiu {status}"));
    }
    executar(
        &[
            "import".into(),
            "--change".into(),
            format!("LABEL org.e2e.commit={commit}"),
            "--change".into(),
            format!("LABEL org.e2e.sha256={sha256}"),
            tar.display().to_string(),
            imagem.clone(),
        ],
        None,
        PRAZO_PADRAO,
    )?;
    Ok(imagem)
}

/// O caminho do binário do Burburinho dentro da imagem
/// dele: é o comando que a instância e as operações
/// descartáveis executam.
pub const BINARIO_NA_IMAGEM: &str = "/usr/local/bin/burburinho";

/// O cadeado dos testes que mexem em `E2E_PODMAN_BIN`:
/// a variável é global ao processo e os módulos de
/// teste da crate dividem o mesmo processo — um cadeado
/// por módulo não serializa nada entre módulos.
#[cfg(test)]
pub(crate) static CADEADO_TESTES: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
mod testes {
    use super::*;

    use super::CADEADO_TESTES as CADEADO;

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
            "e2e-conteiner-falso-{}-{}",
            std::process::id(),
            corpo.len()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir do falso");
        let bin = dir.join("podman-falso");
        std::fs::write(&bin, format!("#!/bin/sh\n{corpo}\n")).expect("falso");
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).expect("permissão");
        bin
    }

    #[test]
    fn argumentos_base_carregam_o_modelo_da_bancada() {
        let args = argumentos_base();
        let texto = args.join(" ");
        assert!(texto.contains("--network host"), "{texto}");
        assert!(texto.contains("--cgroups=disabled"), "{texto}");
        assert!(texto.contains("/proc:/proc:rw"), "{texto}");
    }

    #[test]
    fn executar_devolve_saida_e_erro_da_ferramenta() {
        let _g = CADEADO.lock().expect("cadeado");
        let bin = podman_falso("echo saida-do-runtime\nexit 0");
        unsafe { definir_podman(&bin) };
        let ok = executar(&["ps".into()], None, Duration::from_secs(10)).expect("execução ok");
        assert!(ok.contains("saida-do-runtime"), "{ok}");

        let bin = podman_falso("echo motivo\nexit 3");
        unsafe { definir_podman(&bin) };
        let erro =
            executar(&["ps".into()], None, Duration::from_secs(10)).expect_err("exit 3 é erro");
        assert!(erro.contains("saiu"), "{erro}");
        assert!(erro.contains("motivo"), "{erro}");
        unsafe { limpar_podman() };
    }

    #[test]
    fn executar_respeita_o_prazo_da_bancada() {
        let _g = CADEADO.lock().expect("cadeado");
        let bin = podman_falso("sleep 300");
        unsafe { definir_podman(&bin) };
        let t0 = Instant::now();
        let erro = executar(&["ps".into()], None, Duration::from_secs(3))
            .expect_err("runtime travado é erro de prazo");
        assert!(erro.contains("excedeu o prazo"), "{erro}");
        assert!(t0.elapsed() < Duration::from_secs(30));
        unsafe { limpar_podman() };
    }

    #[test]
    fn executar_entrega_o_stdin() {
        let _g = CADEADO.lock().expect("cadeado");
        let bin = podman_falso("cat");
        unsafe { definir_podman(&bin) };
        let ok = executar(
            &["run".into(), "-i".into()],
            Some(b"senha-de-teste\n"),
            Duration::from_secs(10),
        )
        .expect("stdin entregue");
        assert!(ok.contains("senha-de-teste"), "{ok}");
        unsafe { limpar_podman() };
    }

    /// Um podman falso que registra cada invocação num
    /// arquivo de log e responde pelo roteiro dado.
    fn podman_registrando(roteiro: &str) -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!(
            "e2e-conteiner-reg-{}-{}",
            std::process::id(),
            roteiro.len()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir do falso");
        let log = dir.join("chamadas.log");
        let bin = dir.join("podman-falso");
        std::fs::write(
            &bin,
            format!("#!/bin/sh\necho \"$@\" >> '{}'\n{roteiro}\n", log.display()),
        )
        .expect("falso");
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).expect("permissão");
        (bin, log)
    }

    #[test]
    fn existe_traduz_as_saidas_do_runtime() {
        let _g = CADEADO.lock().expect("cadeado");
        let bin = podman_falso("exit 0");
        unsafe { definir_podman(&bin) };
        assert!(existe("e2e-x").expect("existe"), "exit 0 é presença");

        let bin = podman_falso("exit 1");
        unsafe { definir_podman(&bin) };
        assert!(!existe("e2e-x").expect("não existe"), "exit 1 é ausência");

        // Qualquer outra saída é erro de comunicação —
        // nunca ausência presumida.
        let bin = podman_falso("echo pane >&2\nexit 3");
        unsafe { definir_podman(&bin) };
        assert!(existe("e2e-x").is_err(), "exit 3 é erro");
        unsafe { limpar_podman() };
    }

    #[test]
    fn rotulo_le_existencia_antes_do_inspect() {
        let _g = CADEADO.lock().expect("cadeado");
        // Sem imagem: None, sem erro.
        let bin = podman_falso("if [ \"$1 $2\" = \"image exists\" ]; then exit 1; fi\nexit 125");
        unsafe { definir_podman(&bin) };
        assert_eq!(
            rotulo_imagem("localhost/x:1", "org.e2e.commit").expect("sem imagem"),
            None
        );

        // Com imagem e rótulo: o valor.
        let bin = podman_falso(
            "if [ \"$1 $2\" = \"image exists\" ]; then exit 0; fi\necho valor-do-rotulo",
        );
        unsafe { definir_podman(&bin) };
        assert_eq!(
            rotulo_imagem("localhost/x:1", "org.e2e.commit").expect("com rótulo"),
            Some("valor-do-rotulo".to_string())
        );

        // Com imagem e sem rótulo: None.
        let bin =
            podman_falso("if [ \"$1 $2\" = \"image exists\" ]; then exit 0; fi\necho '<no value>'");
        unsafe { definir_podman(&bin) };
        assert_eq!(
            rotulo_imagem("localhost/x:1", "org.e2e.commit").expect("sem rótulo"),
            None
        );

        // Erro do runtime na existência (nem 0 nem 1):
        // erro devolvido, nunca ausência presumida.
        let bin = podman_falso("echo pane >&2\nexit 3");
        unsafe { definir_podman(&bin) };
        assert!(
            rotulo_imagem("localhost/x:1", "org.e2e.commit").is_err(),
            "exit 3 na existência é erro"
        );
        unsafe { limpar_podman() };
    }

    #[test]
    fn subir_e_descartavel_montam_a_linha_da_bancada() {
        let _g = CADEADO.lock().expect("cadeado");
        let (bin, _log) = podman_registrando("echo \"$@\"");
        unsafe { definir_podman(&bin) };
        let montagens = [Montagem {
            origem: PathBuf::from("/tmp/inst"),
            destino: PathBuf::from("/tmp/inst"),
            somente_leitura: false,
        }];
        let ambiente_caminho = PathBuf::from("/tmp/inst/ca.crt");
        let saida = subir_destacado(
            "e2e-x",
            "localhost/img:1",
            &montagens,
            &[("SSL_CERT_FILE", &ambiente_caminho)],
            &["prosody".to_string(), "-F".to_string()],
        )
        .expect("subir");
        for trecho in [
            "run -d --name e2e-x",
            "--network host",
            "--cgroups=disabled",
            "/proc:/proc:rw",
            "/tmp/inst:/tmp/inst",
            "SSL_CERT_FILE=/tmp/inst/ca.crt",
            "localhost/img:1",
            "prosody -F",
        ] {
            assert!(saida.contains(trecho), "faltou {trecho:?} em {saida}");
        }

        let saida = executar_descartavel(
            "localhost/img:1",
            &montagens,
            &[],
            &["user".to_string(), "add".to_string()],
            Some(b"senha\n"),
        )
        .expect("descartável");
        assert!(saida.contains("run --rm -i"), "{saida}");
        assert!(saida.contains("user add"), "{saida}");
        unsafe { limpar_podman() };
    }

    #[test]
    fn parar_remover_para_e_remove_pelo_nome() {
        let _g = CADEADO.lock().expect("cadeado");
        let (bin, log) = podman_registrando("exit 0");
        unsafe { definir_podman(&bin) };
        parar_remover("e2e-x");
        let chamadas = std::fs::read_to_string(&log).expect("log de chamadas");
        assert!(chamadas.contains("stop -t 2 e2e-x"), "{chamadas}");
        assert!(chamadas.contains("rm -f e2e-x"), "{chamadas}");
        unsafe { limpar_podman() };
    }

    #[test]
    fn garantir_imagem_importa_com_os_rotulos_do_artefato() {
        let _g = CADEADO.lock().expect("cadeado");
        // O runtime falso diz que a imagem não existe e
        // aceita o import; o log guarda a linha chamada.
        let (bin, log) =
            podman_registrando("if [ \"$1 $2\" = \"image exists\" ]; then exit 1; fi\nexit 0");
        unsafe { definir_podman(&bin) };
        let staging =
            std::env::temp_dir().join(format!("e2e-conteiner-img-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&staging);
        let commit = "aaaaaaaabbbbbbbbccccccccdddddddd00001111";
        let imagem = garantir_imagem_burburinho(commit, Path::new("/bin/true"), "cafe", &staging)
            .expect("imagem garantida");
        assert_eq!(imagem, "localhost/e2e-burburinho:aaaaaaaabbbb");
        let chamadas = std::fs::read_to_string(&log).expect("log de chamadas");
        assert!(chamadas.contains("import"), "{chamadas}");
        assert!(
            chamadas.contains(&format!("org.e2e.commit={commit}")),
            "{chamadas}"
        );
        assert!(chamadas.contains("org.e2e.sha256=cafe"), "{chamadas}");
        // A rootfs montada carrega o binário e a closure
        // de bibliotecas dele — imagem sem biblioteca é
        // artefato quebrado, não atalho.
        let raiz = staging.join("rootfs");
        assert!(
            raiz.join("usr/local/bin/burburinho").exists(),
            "binário na rootfs"
        );
        let mut tem_biblioteca = false;
        for entrada in std::fs::read_dir(raiz.join("lib/x86_64-linux-gnu"))
            .into_iter()
            .flatten()
            .flatten()
        {
            if entrada.file_name().to_string_lossy().contains(".so") {
                tem_biblioteca = true;
            }
        }
        if !tem_biblioteca && let Ok(rd) = std::fs::read_dir(raiz.join("lib64")) {
            tem_biblioteca = rd
                .flatten()
                .any(|e| e.file_name().to_string_lossy().contains(".so"));
        }
        assert!(tem_biblioteca, "closure de bibliotecas na rootfs");
        let _ = std::fs::remove_dir_all(&staging);
        unsafe { limpar_podman() };
    }

    #[test]
    fn garantir_imagem_reusa_a_etiquetada_e_reconstroi_a_errada() {
        let _g = CADEADO.lock().expect("cadeado");
        let commit = "aaaaaaaabbbbbbbbccccccccdddddddd00001111";
        let staging =
            std::env::temp_dir().join(format!("e2e-conteiner-img2-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&staging);

        // Imagem presente com o rótulo do commit: reusa
        // sem importar de novo.
        let roteiro =
            format!("if [ \"$1 $2\" = \"image exists\" ]; then exit 0; fi\necho {commit}");
        let (bin, log) = podman_registrando(&roteiro);
        unsafe { definir_podman(&bin) };
        let imagem = garantir_imagem_burburinho(commit, Path::new("/bin/true"), "cafe", &staging)
            .expect("reuso");
        assert_eq!(imagem, "localhost/e2e-burburinho:aaaaaaaabbbb");
        let chamadas = std::fs::read_to_string(&log).expect("log de chamadas");
        assert!(
            !chamadas.contains("import"),
            "reuso não importa: {chamadas}"
        );

        // Imagem presente com rótulo de outro commit:
        // reconstrói (importa), nunca aceita a errada.
        let (bin, log) = podman_registrando(
            "if [ \"$1 $2\" = \"image exists\" ]; then exit 0; fi\necho outro-commit-qualquer",
        );
        unsafe { definir_podman(&bin) };
        garantir_imagem_burburinho(commit, Path::new("/bin/true"), "cafe", &staging)
            .expect("reconstrução");
        let chamadas = std::fs::read_to_string(&log).expect("log de chamadas");
        assert!(
            chamadas.contains("import"),
            "rótulo errado reconstrói: {chamadas}"
        );
        let _ = std::fs::remove_dir_all(&staging);
        unsafe { limpar_podman() };
    }
}
