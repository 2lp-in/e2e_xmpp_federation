//! Aceite do ticket #8: a suíte de contrato contra o driver
//! do Openfire, a rodada c2s com o agente validador e a
//! rodada s2s com o peer roteirizado — tudo contra um
//! Openfire 5.1.2 descartável, configurado do zero pela
//! bancada (docs/openfire.md).

use e2e_xmpp_federation::contrato::executar_suite;
use e2e_xmpp_federation::driver::{Capacidades, CenarioCertificado, Pedido};
use e2e_xmpp_federation::openfire::OpenfireDriver;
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
        // Medido no disco#info do 5.1.2 pinado (53
        // variáveis de feature): nenhuma urn:xmpp:mam:* —
        // MAM no Openfire é do plugin Monitoring, que o
        // .deb oficial não traz (só admin e search).
        mam: false,
        carbons: true,
        stream_management: true,
        dialback: true,
        websocket: false,
        // Os listeners de TLS direto c2s e s2s sobem nas
        // portas sorteadas (propriedades XML medidas no
        // spike): a bancada declara o que o artefato
        // pinado tem.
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
fn suite_de_contrato_contra_o_openfire() {
    let _trava = travar();
    let mut d = OpenfireDriver::novo();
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
    let t = e2e_xmpp_federation::rodada::c2s::openfire();
    // A coreografia inteira da SPEC-001, na numeração
    // dela: C1 login, C2 TLS direto, C3 roster/presença,
    // C4 ao vivo, C5 offline, C8 SM.
    for f in ["C1", "C2", "C3", "C4", "C5", "C8"] {
        assert_passa(&t, f);
    }
    // C7 é divergência nomeada medida (ticket #8): o
    // Openfire gera o carbon received pro JID completo
    // (controle positivo do próprio passo), mas não pra
    // mensagem ao JID bare, que é a forma da
    // coreografia. Se um dia gerar, este assert pede a
    // revisão da guarda.
    let c7 = celula(&t, "C7");
    assert!(
        matches!(c7.resultado, Resultado::Divergencia { .. }),
        "C7 devia ser a divergência nomeada do carbon bare: {:?} (evidência: {})",
        c7.resultado,
        c7.evidencia
    );
    // C6 (MAM) não é cobrado: o artefato pinado não
    // anuncia MAM (ver capacidades()) — a célula nasce
    // declarada, com a evidência da medição.
    let c6 = celula(&t, "C6");
    assert!(
        matches!(c6.resultado, Resultado::NaoSuportado(_)),
        "C6 devia nascer não suportado (declarado): {:?} (evidência: {})",
        c6.resultado,
        c6.evidencia
    );
    assert!(
        t.desmontagem.is_some(),
        "a rodada devia desmontar com prova"
    );
}

#[test]
fn rodada_s2s_external_com_o_peer() {
    let _trava = travar();
    let t = e2e_xmpp_federation::rodada::s2s::openfire();
    assert_passa(&t, "S2");
    assert!(
        t.desmontagem.is_some(),
        "a rodada devia desmontar com prova"
    );
}
