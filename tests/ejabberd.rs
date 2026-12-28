//! Aceite do ticket #7: a suíte de contrato contra o driver
//! do ejabberd, a rodada c2s com o agente validador e a
//! rodada s2s com o peer roteirizado — tudo contra um
//! ejabberd 23.10 descartável, configurado do zero pela
//! bancada (docs/ejabberd.md).

use e2e_xmpp_federation::contrato::executar_suite;
use e2e_xmpp_federation::driver::{Capacidades, CenarioCertificado, Pedido};
use e2e_xmpp_federation::ejabberd::EjabberdDriver;
use e2e_xmpp_federation::rodada::{Celula, Resultado, TrilhaResultado};
use std::sync::Mutex;

/// Os testes deste arquivo sobem servidores reais e dividem
/// a máquina: rodam um de cada vez, travados nesta mutex —
/// em paralelo, os prazos de subida e entrega viram loteria
/// de escalonamento (provado na linha de base da mutação).
static TRAVA: Mutex<()> = Mutex::new(());

fn travar() -> std::sync::MutexGuard<'static, ()> {
    TRAVA.lock().unwrap_or_else(|e| e.into_inner())
}

fn capacidades() -> Capacidades {
    Capacidades {
        mam: true,
        carbons: true,
        stream_management: true,
        dialback: true,
        websocket: false,
        // O ejabberd oferece c2s em TLS direto (listener
        // com `tls: true`, a forma da XEP-0368): a bancada
        // declara o que o artefato pinado tem — o spike do
        // ticket confere contra o 23.10-1 antes da rodada.
        direct_tls: true,
        pep: false,
    }
}

fn pedido() -> Pedido {
    Pedido {
        dominio: "alfa.test".to_string(),
        cenario: CenarioCertificado::CaBancada,
        capacidades: capacidades(),
    }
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
        "{funcao} devia passar: {:?} (evidência: {})",
        c.resultado,
        c.evidencia
    );
}

#[test]
fn suite_de_contrato_contra_o_ejabberd() {
    let _trava = travar();
    let mut d = EjabberdDriver::novo();
    let rel = executar_suite(&mut d, &pedido());
    assert!(
        rel.aprovado(),
        "itens reprovados: {:?}",
        rel.reprovados().collect::<Vec<_>>()
    );
}

#[test]
fn rodada_c2s_com_o_agente_validador() {
    let _trava = travar();
    let t = e2e_xmpp_federation::rodada::c2s::ejabberd();
    // A coreografia inteira da SPEC-001, na numeração
    // dela: C1 login, C2 TLS direto, C3 roster/presença,
    // C4 ao vivo, C5 offline, C6 MAM, C7 carbons, C8 SM.
    for f in ["C1", "C2", "C3", "C4", "C5", "C6", "C7", "C8"] {
        assert_passa(&t, f);
    }
    assert!(
        t.desmontagem.is_some(),
        "a rodada devia desmontar com prova"
    );
}

#[test]
fn rodada_s2s_external_com_o_peer() {
    let _trava = travar();
    let t = e2e_xmpp_federation::rodada::s2s::ejabberd();
    assert_passa(&t, "S2");
    assert!(
        t.desmontagem.is_some(),
        "a rodada devia desmontar com prova"
    );
}
