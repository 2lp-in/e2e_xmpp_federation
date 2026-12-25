//! Aceite do ticket #11: a federação SUT×SUT —
//! Burburinho (beta.test) × Prosody (alfa.test)
//! federando de verdade, nos dois sentidos, com o DNS
//! de bancada compartilhado e a âncora única da
//! rodada. O desenho mora em docs/rodada-inaugural.md;
//! as trilhas moram na biblioteca (`rodada::federacao`)
//! e são as mesmas que o binário `runner` executa na
//! rodada inaugural.

use e2e_xmpp_federation::rodada::{Celula, Resultado, Trilha, TrilhaResultado, executar_rodada};
use std::sync::Mutex;

/// Os testes deste arquivo sobem dois servidores reais
/// e o respondedor DNS da rodada: rodam um de cada vez,
/// travados nesta mutex, como os dos drivers.
static TRAVA: Mutex<()> = Mutex::new(());

fn travar() -> std::sync::MutexGuard<'static, ()> {
    TRAVA.lock().unwrap_or_else(|e| e.into_inner())
}

fn celula(t: &TrilhaResultado, funcao: &str) -> Celula {
    t.celulas
        .iter()
        .find(|c| c.funcao == funcao)
        .cloned()
        .unwrap_or_else(|| panic!("trilha {} sem célula {funcao}", t.nome))
}

fn assert_passa(t: &TrilhaResultado, funcao: &str) {
    let c = celula(t, funcao);
    assert!(
        matches!(c.resultado, Resultado::Passa),
        "{funcao} devia passar: {:?} (evidência: {})\nplacar inteiro da trilha {}:\n{}",
        c.resultado,
        c.evidencia,
        t.nome,
        t.celulas
            .iter()
            .map(|x| format!("  {} = {:?} ({})", x.funcao, x.resultado, x.evidencia))
            .collect::<Vec<_>>()
            .join("\n")
    );
}

#[test]
fn federacao_sut_x_sut_nos_dois_sentidos() {
    let _trava = travar();
    let rodada = executar_rodada(vec![Trilha::Federacao]);
    assert!(!rodada.tem_falha(), "rodada: {rodada:?}");
    assert_eq!(rodada.codigo_saida(), 0);
    let t = rodada.trilha("s2s:federacao").expect("trilha federacao");
    // S1 descoberta, S2 EXTERNAL com mensagem ida e
    // volta, S3 presença cruzada com a régua do
    // não-vaza-antes-do-aceite — a coreografia s2s da
    // SPEC-001 entre os dois SUTs, sem peer no meio.
    for f in ["S1", "S2", "S3"] {
        assert_passa(t, f);
    }
    // O caminho de autenticação fica registrado na
    // evidência do S2, sem maquiagem (régua da SPEC).
    let s2 = celula(t, "S2");
    assert!(
        s2.evidencia.contains("EXTERNAL"),
        "o S2 devia registrar o caminho EXTERNAL: {}",
        s2.evidencia
    );
    assert!(
        t.desmontagem.is_some(),
        "a rodada devia desmontar os dois lados com prova"
    );
}

#[test]
fn federacao_le_dos_dois_lados() {
    let _trava = travar();
    let rodada = executar_rodada(vec![Trilha::FederacaoLe]);
    assert!(!rodada.tem_falha(), "rodada: {rodada:?}");
    let t = rodada
        .trilha("s2s:federacao-le")
        .expect("trilha federacao-le");
    // S4: os dois lados em certificado estilo Let's
    // Encrypt (só serverAuth) e a via estabelece por
    // EXTERNAL do mesmo jeito — exigir clientAuth é o
    // defeito do burburinho#50.
    assert_passa(t, "S4");
    let s4 = celula(t, "S4");
    assert!(
        s4.evidencia.contains("EXTERNAL"),
        "o S4 devia registrar o caminho EXTERNAL: {}",
        s4.evidencia
    );
    assert!(
        t.desmontagem.is_some(),
        "a rodada devia desmontar os dois lados com prova"
    );
}
