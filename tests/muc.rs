//! Aceite do ticket #56: a trilha MUC mede no fio o
//! degrau 4 inteiro do Burburinho (MUC1–MUC8,
//! burburinho#72–#79), no commit do degrau completo
//! declarado em `docs/muc.md`. Contra o Burburinho
//! descartável, como todo SUT deste instrumento.

use e2e_xmpp_federation::rodada::Resultado;
use e2e_xmpp_federation::rodada::matriz::consolidar_matriz;
use e2e_xmpp_federation::rodada::{Trilha, escrever_pacote, executar_rodada};
use std::path::PathBuf;

/// As rodadas desta suíte dividem o ambiente do
/// processo (a sobreposição de commit do driver) e o
/// cache do artefato: uma trava por suíte, pra elas
/// nunca correrem em paralelo no mesmo binário.
static TRAVA: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn trava() -> std::sync::MutexGuard<'static, ()> {
    TRAVA.lock().unwrap_or_else(|e| e.into_inner())
}

#[test]
fn trilha_muc_mede_o_degrau_4_inteiro() {
    let _trava = trava();
    assert_eq!(Trilha::MucBurburinho.nome(), "c2s:burburinho-muc");
    let rodada = executar_rodada(vec![Trilha::MucBurburinho]);
    assert_eq!(rodada.codigo_saida(), 0, "{rodada:?}");
    let t = &rodada.trilhas[0];
    assert_eq!(t.nome, "c2s:burburinho-muc");
    assert!(
        t.sut.contains("f9d22e2f30cd98affda679b48dea41b2ef3e093d"),
        "a trilha mede o commit do degrau 4 completo, veio {}",
        t.sut
    );
    assert!(!t.tem_falha(), "{t:?}");
    for f in [
        "MUC1", "MUC2", "MUC3", "MUC4", "MUC5", "MUC6", "MUC7", "MUC8",
    ] {
        let c = t.celula(f).unwrap_or_else(|| panic!("sem célula {f}"));
        assert!(
            matches!(c.resultado, Resultado::Passa),
            "{f} devia passar (degrau 4 entregue), veio {} — {:?}",
            c.resultado.rotulo(),
            c.resultado.detalhe()
        );
    }
}

#[test]
fn rodada_muc_entra_na_matriz_consolidada() {
    let _trava = trava();
    let raiz = dir_temporaria();
    let sessoes = raiz.join("sessions");
    std::fs::create_dir_all(&sessoes).expect("sessions");
    let rodada = executar_rodada(vec![Trilha::MucBurburinho]);
    escrever_pacote(
        &rodada,
        &sessoes,
        "2026-12-27",
        "muc-degrau4",
        "runner --trilha c2s:burburinho-muc",
    )
    .expect("pacote muc");
    let entradas =
        consolidar_matriz(&sessoes, &raiz.join("matriz-consolidada.md")).expect("consolida");
    assert_eq!(entradas.len(), 8);
    assert_eq!(entradas.iter().filter(|e| e.estado == "passa").count(), 8);
    assert_eq!(
        entradas
            .iter()
            .filter(|e| e.estado == "aguardando SUT")
            .count(),
        0
    );
}

fn dir_temporaria() -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "e2e-muc-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("relógio")
            .as_nanos()
    ));
    std::fs::create_dir_all(&d).expect("cria dir");
    d
}
