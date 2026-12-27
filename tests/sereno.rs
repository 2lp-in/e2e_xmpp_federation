//! Aceite do ticket #13, atualizado pela remedição
//! do #55: o Sereno como sistema sob teste. A sonda
//! mede o artefato no commit pinado (o merge do
//! sereno#17: store e transporte entregues como
//! módulos, mas o binário só exercita o boot do
//! store — banner e saída, sem daemon nem escuta) e
//! a trilha via Sereno passa a ser executada —
//! Prosody descartável sobe, a sonda roda, a
//! desmontagem é provada — com as células em
//! `aguardando SUT` sustentadas pela evidência
//! medida e o gate atual nomeado: falta o serviço
//! montado (API e sessão), sem ticket no repo do
//! Sereno. O desenho mora em `docs/sereno.md`.

use e2e_xmpp_federation::rodada::matriz::consolidar_matriz;
use e2e_xmpp_federation::rodada::{Resultado, Trilha, escrever_pacote, executar_rodada};
use e2e_xmpp_federation::sereno::{SondaSereno, preparar_artefato};

/// As rodadas desta suíte dividem o cache do artefato
/// do Sereno: uma trava por suíte.
static TRAVA: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn trava() -> std::sync::MutexGuard<'static, ()> {
    TRAVA.lock().unwrap_or_else(|e| e.into_inner())
}

#[test]
fn sonda_mede_o_sereno_no_commit_pinado() {
    let _trava = trava();
    let artefato = preparar_artefato().expect("artefato do sereno");
    assert!(
        artefato.commit.starts_with("d23417a47a5c"),
        "commit fora do pino: {}",
        artefato.commit
    );
    let sonda = SondaSereno::subir(&artefato).expect("a sonda sobe o artefato");
    let rel = sonda.relatorio();
    // O binário do commit atual, medido: apresenta
    // o banner do boot do store, sai sozinho com
    // código 0 e não abre escuta nenhuma — o serviço
    // (API e sessão) ainda não foi montado, então
    // não há daemon pra segurar sessão.
    assert!(
        rel.banner.contains("sereno"),
        "banner sem o nome do SUT: {}",
        rel.banner
    );
    assert_eq!(rel.codigo_saida, Some(0), "{rel:?}");
    assert!(
        rel.portas_escutando.is_empty(),
        "esqueleto com escuta aberta: {:?}",
        rel.portas_escutando
    );
    let prova = sonda.desmontar().expect("desmontar");
    assert!(prova.processo_ausente, "{prova:?}");
}

#[test]
fn trilha_via_sereno_executa_e_mede_o_aguardando() {
    let _trava = trava();
    let rodada = executar_rodada(vec![Trilha::CochichoViaSereno]);
    assert_eq!(rodada.codigo_saida(), 0, "{rodada:?}");
    let t = &rodada.trilhas[0];
    assert!(!t.tem_falha(), "{t:?}");
    // A trilha executou de verdade: o Prosody
    // descartável subiu e a desmontagem foi provada.
    assert!(
        t.desmontagem.is_some(),
        "trilha sem prova de desmontagem: {t:?}"
    );
    for f in [
        "C1", "C2", "C3", "C4", "C5", "C6", "C7", "C8", "OM1", "OM2", "OM3",
    ] {
        let c = t.celula(f).unwrap_or_else(|| panic!("sem célula {f}"));
        match &c.resultado {
            Resultado::AguardandoSut(detalhe) => {
                assert!(
                    detalhe.contains("sereno#8") && detalhe.contains("sereno#9"),
                    "{f}: gates do SUT não nomeados: {detalhe}"
                );
                assert!(
                    detalhe.contains("fechados")
                        && detalhe.contains("serviço montado")
                        && detalhe.contains("não tem ticket"),
                    "{f}: o gate atual (serviço sem ticket) não está nomeado: {detalhe}"
                );
                assert!(
                    !detalhe.contains("sem o transporte") && !detalhe.contains("sem o store"),
                    "{f}: detalhe velho, dos gates abertos: {detalhe}"
                );
                assert!(
                    !c.evidencia.is_empty(),
                    "{f}: aguardando sem evidência medida"
                );
            }
            outro => panic!("{f} devia aguardar o SUT, veio {}", outro.rotulo()),
        }
    }
}

#[test]
fn rodada_via_sereno_entra_na_matriz_consolidada() {
    let _trava = trava();
    let raiz = std::env::temp_dir().join(format!("e2e-sereno-matriz-{}", std::process::id()));
    let sessoes = raiz.join("sessions");
    std::fs::create_dir_all(&sessoes).expect("sessions");
    let rodada = executar_rodada(vec![Trilha::CochichoViaSereno]);
    assert_eq!(rodada.codigo_saida(), 0, "{rodada:?}");
    escrever_pacote(
        &rodada,
        &sessoes,
        "2026-12-26",
        "sereno",
        "runner --trilha c2s:cochicho-via-sereno",
    )
    .expect("pacote sereno");
    let entradas =
        consolidar_matriz(&sessoes, &raiz.join("matriz-consolidada.md")).expect("consolida");
    let c1 = entradas
        .iter()
        .find(|e| e.funcao == "C1" && e.trilha == "c2s:cochicho-via-sereno")
        .expect("C1 via sereno na matriz");
    assert_eq!(c1.estado, "aguardando SUT");
    let _ = std::fs::remove_dir_all(&raiz);
}

// ——— A bateria da fase 7: artefatos falsos e o
// preparo frio. Os mutantes da sonda e do preparo
// escaparam porque os testes de aceite só dirigem o
// esqueleto real com o cache quente; aqui o artefato
// é um roteiro de shell sob o nosso controle e o
// cache nasce vazio.

use e2e_xmpp_federation::sereno::Artefato;
use std::io::Write as _;
use std::path::PathBuf;

fn dir_temporaria(rotulo: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("e2e-sereno-aceite-{}-{rotulo}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("dir temporária");
    d
}

fn artefato_falso(rotulo: &str, roteiro: &str) -> Artefato {
    let d = dir_temporaria(rotulo);
    let binario = d.join("sereno-falso");
    let mut f = std::fs::File::create(&binario).expect("roteiro");
    f.write_all(roteiro.as_bytes()).expect("escreve o roteiro");
    drop(f);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&binario, std::fs::Permissions::from_mode(0o755))
            .expect("chmod do roteiro");
    }
    Artefato {
        commit: "falso".to_string(),
        binario,
    }
}

fn processo_vivo(pid: &str) -> bool {
    PathBuf::from(format!("/proc/{pid}")).exists()
}

#[test]
fn sonda_do_sereno_falso_fica_de_pe() {
    let _trava = trava();
    let d = dir_temporaria("pid");
    let pid_file = d.join("pid");
    let roteiro = format!(
        "#!/bin/sh\necho $$ > \"{}\"\nexec sleep 60\n",
        pid_file.display()
    );
    let artefato = artefato_falso("daemon", &roteiro);
    let inicio = std::time::Instant::now();
    let sonda = SondaSereno::subir(&artefato).expect("a sonda sobe o daemon falso");
    let decorrido = inicio.elapsed();
    let rel = sonda.relatorio();
    assert!(rel.ficou_de_pe, "{rel:?}");
    assert_eq!(rel.codigo_saida, None, "{rel:?}");
    // A janela é de verdade: quem troca a comparação
    // do prazo devolve "de pé" na primeira volta, sem
    // esperar — o tempo decorrido denuncia.
    assert!(
        decorrido >= std::time::Duration::from_secs(4),
        "a sonda não esperou a janela: {decorrido:?}"
    );
    let pid = std::fs::read_to_string(&pid_file).expect("o pid do daemon");
    let pid = pid.trim();
    assert!(processo_vivo(pid), "o daemon falso não está de pé");
    let prova = sonda.desmontar().expect("desmontar");
    assert!(prova.completa(), "{prova:?}");
    assert!(!processo_vivo(pid), "a desmontagem não matou o daemon");
}

#[test]
fn sonda_do_sereno_falso_morre_no_drop() {
    let _trava = trava();
    let d = dir_temporaria("pid-drop");
    let pid_file = d.join("pid");
    let roteiro = format!(
        "#!/bin/sh\necho $$ > \"{}\"\nexec sleep 60\n",
        pid_file.display()
    );
    let artefato = artefato_falso("daemon-drop", &roteiro);
    let sonda = SondaSereno::subir(&artefato).expect("a sonda sobe");
    let pid = std::fs::read_to_string(&pid_file).expect("o pid");
    let pid = pid.trim().to_string();
    assert!(processo_vivo(&pid));
    drop(sonda);
    assert!(
        !processo_vivo(&pid),
        "o Drop não matou o processo esquecido"
    );
}

#[test]
fn sonda_do_sereno_falso_junta_as_saidas() {
    let _trava = trava();
    let artefato = artefato_falso(
        "banner",
        "#!/bin/sh\necho saida-padrao-da-sonda\necho saida-de-erro-da-sonda >&2\n",
    );
    let sonda = SondaSereno::subir(&artefato).expect("a sonda sobe");
    let rel = sonda.relatorio();
    assert_eq!(rel.codigo_saida, Some(0), "{rel:?}");
    assert_eq!(
        rel.banner, "saida-padrao-da-sonda\nsaida-de-erro-da-sonda",
        "o banner tinha que juntar as duas saídas com a quebra"
    );
    let prova = sonda.desmontar().expect("desmontar");
    assert!(prova.completa(), "{prova:?}");
}

#[test]
fn preparo_frio_do_sereno_constroi_do_zero() {
    let _trava = trava();
    // Cache vazio de propósito: o caminho frio
    // (localizar, clonar, checkout, travar, compilar)
    // é o que os outros testes nunca exercitam — os
    // mutantes das negações do preparo moram nele.
    // O cache frio mora no MESMO filesystem da fonte:
    // o clone --local usa hardlink e /tmp é outro
    // dispositivo (falha medida: cross-device link).
    let d = PathBuf::from(std::env::var("HOME").expect("HOME")).join(format!(
        ".cache/e2e-sereno-testes-{}-frio",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("cache frio");
    // SAFETY: a trava desta suíte serializa os
    // testes do binário, e a variável é restaurada
    // logo depois da chamada — nenhum outro fio
    // deste processo lê o ambiente no intervalo.
    unsafe { std::env::set_var("XDG_CACHE_HOME", &d) };
    let artefato = preparar_artefato();
    unsafe { std::env::remove_var("XDG_CACHE_HOME") };
    let artefato = artefato.expect("o preparo frio");
    assert!(artefato.binario.exists(), "{}", artefato.binario.display());
    assert!(artefato.commit.starts_with("d23417a47a5c"));
    // E o segundo preparo, já quente, devolve o
    // mesmo artefato sem reconstruir.
    unsafe { std::env::set_var("XDG_CACHE_HOME", &d) };
    let de_novo = preparar_artefato();
    unsafe { std::env::remove_var("XDG_CACHE_HOME") };
    let de_novo = de_novo.expect("o preparo quente");
    assert_eq!(de_novo.binario, artefato.binario);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn preparo_do_sereno_respeita_a_sobreposicao_do_commit() {
    let _trava = trava();
    // A sobreposição E2E_SERENO_COMMIT é o caminho
    // que nenhum outro teste anda: sem ela, a guarda
    // do filtro (o `!` de string vazia) é invisível.
    // O commit alvo é o head da branch do transporte
    // que o merge do pino (sereno#17) integrou —
    // existe no clone e constrói igual.
    // SAFETY: a trava serializa o binário e a
    // variável é removida logo depois, como no
    // preparo frio.
    unsafe { std::env::set_var("E2E_SERENO_COMMIT", "fb3698e") };
    let artefato = preparar_artefato();
    unsafe { std::env::remove_var("E2E_SERENO_COMMIT") };
    let artefato = artefato.expect("o preparo com sobreposição");
    assert_eq!(
        artefato.commit, "fb3698e",
        "a sobreposição foi ignorada: {}",
        artefato.commit
    );
    assert!(artefato.binario.exists());
}
