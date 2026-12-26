//! Aceite do ticket #14: a rodada do par
//! Sereno/Cochicho. As duas trilhas executam numa
//! rodada só e produzem o placar do pacote; e o
//! registro expresso da proibição de bancada ao
//! vivo mora na documentação permanente dos dois
//! SUTs. O desenho mora em
//! `docs/aceite-sereno-cochicho.md`.

use e2e_xmpp_federation::rodada::matriz::consolidar_matriz;
use e2e_xmpp_federation::rodada::{Resultado, Trilha, escrever_pacote, executar_rodada};

static TRAVA: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn trava() -> std::sync::MutexGuard<'static, ()> {
    TRAVA.lock().unwrap_or_else(|e| e.into_inner())
}

#[test]
fn registro_da_proibicao_esta_na_documentacao_dos_dois() {
    let raiz = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs");
    let sereno = std::fs::read_to_string(raiz.join("sereno.md")).expect("docs/sereno.md");
    assert!(
        sereno.contains("proibido como bancada de rotina"),
        "o registro expresso não está em docs/sereno.md"
    );
    assert!(
        sereno.contains("aval nomeado da Lumen"),
        "o registro sem a exceção nomeada não é o registro do #14"
    );
    let cochicho = std::fs::read_to_string(raiz.join("cochicho.md")).expect("docs/cochicho.md");
    assert!(
        cochicho.contains("bancada de rotina") || cochicho.contains("aceite-sereno-cochicho"),
        "docs/cochicho.md sem a remissão ao registro"
    );
}

#[test]
fn rodada_do_par_produz_o_placar_das_duas_trilhas() {
    let _trava = trava();
    let rodada = executar_rodada(vec![Trilha::CochichoViaSereno, Trilha::CochichoBurburinho]);
    assert_eq!(rodada.codigo_saida(), 0, "{rodada:?}");
    let via = &rodada.trilhas[0];
    assert!(!via.tem_falha(), "{via:?}");
    assert!(
        via.desmontagem.is_some(),
        "a trilha via Sereno não executou de verdade: {via:?}"
    );
    for f in [
        "C1", "C2", "C3", "C4", "C5", "C6", "C7", "C8", "OM1", "OM2", "OM3",
    ] {
        let c = via.celula(f).unwrap_or_else(|| panic!("sem célula {f}"));
        assert!(
            matches!(c.resultado, Resultado::AguardandoSut(_)),
            "{f} via Sereno devia aguardar o SUT, veio {}",
            c.resultado.rotulo()
        );
        assert!(!c.evidencia.is_empty(), "{f} sem evidência medida");
    }
    let direto = &rodada.trilhas[1];
    assert!(!direto.tem_falha(), "{direto:?}");
    let c1 = direto.celula("C1").expect("C1 do direto");
    assert!(
        matches!(c1.resultado, Resultado::NaoSuportado(_)),
        "C1 direto devia ser o não suportado declarado, veio {}",
        c1.resultado.rotulo()
    );
    let c2 = direto.celula("C2").expect("C2 do direto");
    assert!(
        matches!(c2.resultado, Resultado::NaoExecutado),
        "C2 direto devia parar na pré-condição, veio {}",
        c2.resultado.rotulo()
    );
}

#[test]
fn pacote_do_aceite_entra_na_matriz_consolidada() {
    let _trava = trava();
    let raiz = std::env::temp_dir().join(format!("e2e-aceite-par-{}", std::process::id()));
    let sessoes = raiz.join("sessions");
    std::fs::create_dir_all(&sessoes).expect("sessions");
    let rodada = executar_rodada(vec![Trilha::CochichoViaSereno, Trilha::CochichoBurburinho]);
    assert_eq!(rodada.codigo_saida(), 0, "{rodada:?}");
    escrever_pacote(
        &rodada,
        &sessoes,
        "2026-12-26",
        "aceite-par",
        "runner --trilha c2s:cochicho-via-sereno --trilha c2s:cochicho×burburinho",
    )
    .expect("pacote do aceite");
    let entradas =
        consolidar_matriz(&sessoes, &raiz.join("matriz-consolidada.md")).expect("consolida");
    let via = entradas
        .iter()
        .find(|e| e.funcao == "C1" && e.trilha == "c2s:cochicho-via-sereno")
        .expect("C1 via sereno na matriz");
    assert_eq!(via.estado, "aguardando SUT");
    let direto = entradas
        .iter()
        .find(|e| e.funcao == "C1" && e.trilha == "c2s:cochicho×burburinho")
        .expect("C1 direto na matriz");
    assert_eq!(direto.estado, "não suportado (declarado)");
    let _ = std::fs::remove_dir_all(&raiz);
}
