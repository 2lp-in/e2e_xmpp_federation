//! Aceite do ticket #13: o Sereno como sistema sob
//! teste. A sonda mede o artefato no commit pinado
//! (o esqueleto do Dia Zero: banner e saída, sem
//! daemon nem escuta) e a trilha via Sereno passa a
//! ser executada — Prosody descartável sobe, a sonda
//! roda, a desmontagem é provada — com as células em
//! `aguardando SUT` sustentadas pela evidência
//! medida, gates sereno#8 (store) e sereno#9
//! (transporte) nomeados. O desenho mora em
//! `docs/sereno.md`.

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
        artefato.commit.starts_with("c1eba58ce8a7"),
        "commit fora do pino: {}",
        artefato.commit
    );
    let sonda = SondaSereno::subir(&artefato).expect("a sonda sobe o artefato");
    let rel = sonda.relatorio();
    // O esqueleto do Dia Zero, medido: apresenta o
    // banner, sai sozinho com código 0 e não abre
    // escuta nenhuma — não há daemon pra segurar
    // sessão ainda.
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
    for f in ["C1", "C2", "C3", "C4", "C5", "C6", "C7", "C8", "OM1", "OM2", "OM3"] {
        let c = t.celula(f).unwrap_or_else(|| panic!("sem célula {f}"));
        match &c.resultado {
            Resultado::AguardandoSut(detalhe) => {
                assert!(
                    detalhe.contains("sereno#8") && detalhe.contains("sereno#9"),
                    "{f}: gates do SUT não nomeados: {detalhe}"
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
