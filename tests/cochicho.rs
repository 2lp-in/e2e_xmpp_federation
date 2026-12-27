//! Aceite do ticket #12: o Cochicho como cliente c2s
//! sob teste. A trilha contra o Prosody descartável
//! mede a coreografia pelo transporte do próprio
//! Cochicho (WebSocket RFC 7395); a contra o
//! Burburinho estreia `não suportado (declarado)` —
//! sem transporte comum —; a via Sereno aguarda o
//! bouncer (#13); e o censo do cliente muda de
//! `aguardando SUT` pra `sem implementação`, porque o
//! harness passa a existir e a ausência é do cliente
//! na versão medida. O desenho mora em
//! `docs/cochicho.md`.

use e2e_xmpp_federation::contrato::executar_suite;
use e2e_xmpp_federation::driver::{Capacidades, CenarioCertificado, Pedido};
use e2e_xmpp_federation::prosody::ProsodyDriver;
use e2e_xmpp_federation::rodada::Resultado;
use e2e_xmpp_federation::rodada::matriz::consolidar_matriz;
use e2e_xmpp_federation::rodada::{Trilha, escrever_pacote, executar_rodada};
use std::path::PathBuf;

/// As rodadas desta suíte dividem o cache do artefato
/// do Cochicho e as instâncias descartáveis: uma
/// trava por suíte, pra nunca correrem em paralelo no
/// mesmo binário.
static TRAVA: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn trava() -> std::sync::MutexGuard<'static, ()> {
    TRAVA.lock().unwrap_or_else(|e| e.into_inner())
}

#[test]
fn trilha_cochicho_prosody_mede_a_coreografia_pelo_transporte() {
    let _trava = trava();
    assert_eq!(Trilha::CochichoProsody.nome(), "c2s:cochicho×prosody");
    let rodada = executar_rodada(vec![Trilha::CochichoProsody]);
    assert_eq!(rodada.codigo_saida(), 0, "{rodada:?}");
    let t = &rodada.trilhas[0];
    assert!(!t.tem_falha(), "{t:?}");
    // O SUT é identificado pela versão: o commit
    // pinado da main do Lauda vai no nome do SUT.
    assert!(
        t.sut.contains("e822966e901e"),
        "sut sem o commit pinado: {}",
        t.sut
    );
    for f in ["C1", "C3", "C4", "C5", "C6", "C7", "C8"] {
        let c = t.celula(f).unwrap_or_else(|| panic!("sem célula {f}"));
        assert!(
            matches!(c.resultado, Resultado::Passa),
            "{f} devia passar pelo transporte do Cochicho, veio {} — {:?}",
            c.resultado.rotulo(),
            c.resultado.detalhe()
        );
    }
    // C2: o núcleo só tem transporte WebSocket —
    // declarado, não reprovado.
    let c2 = t.celula("C2").expect("sem célula C2");
    assert!(
        matches!(c2.resultado, Resultado::NaoSuportado(_)),
        "C2 devia ser não suportado (declarado), veio {}",
        c2.resultado.rotulo()
    );
    // A família OMEMO no pino novo (#57): o device
    // OMEMO está na main do Lauda (lauda#270 fechado,
    // PR lauda#282 mergeado) e as três células medem
    // de verdade, dirigidas pela ponta.
    for f in ["OM1", "OM2", "OM3"] {
        let c = t.celula(f).unwrap_or_else(|| panic!("sem célula {f}"));
        assert!(
            matches!(c.resultado, Resultado::Passa),
            "{f} devia passar com o device OMEMO dirigido pela ponta, veio {} — {:?}",
            c.resultado.rotulo(),
            c.resultado.detalhe()
        );
    }
}

#[test]
fn trilha_cochicho_burburinho_sem_transporte_comum() {
    let _trava = trava();
    assert_eq!(Trilha::CochichoBurburinho.nome(), "c2s:cochicho×burburinho");
    let rodada = executar_rodada(vec![Trilha::CochichoBurburinho]);
    assert_eq!(rodada.codigo_saida(), 0, "{rodada:?}");
    let t = &rodada.trilhas[0];
    assert!(!t.tem_falha(), "{t:?}");
    let c1 = t.celula("C1").expect("sem célula C1");
    assert!(
        matches!(c1.resultado, Resultado::NaoSuportado(_)),
        "C1 devia ser não suportado (declarado), veio {}",
        c1.resultado.rotulo()
    );
    for f in ["C2", "C3", "C4", "C5", "C6", "C7", "C8"] {
        let c = t.celula(f).unwrap_or_else(|| panic!("sem célula {f}"));
        assert!(
            matches!(c.resultado, Resultado::NaoExecutado),
            "{f} devia ser não executado (trilha sem pré-condição), veio {}",
            c.resultado.rotulo()
        );
    }
}

#[test]
fn trilha_cochicho_via_sereno_aguarda_o_bouncer() {
    let _trava = trava();
    assert_eq!(Trilha::CochichoViaSereno.nome(), "c2s:cochicho-via-sereno");
    let rodada = executar_rodada(vec![Trilha::CochichoViaSereno]);
    assert_eq!(rodada.codigo_saida(), 0, "{rodada:?}");
    let t = &rodada.trilhas[0];
    assert!(!t.tem_falha(), "{t:?}");
    for f in ["C1", "C2", "C3", "C4", "C5", "C6", "C7", "C8"] {
        let c = t.celula(f).unwrap_or_else(|| panic!("sem célula {f}"));
        match &c.resultado {
            Resultado::AguardandoSut(detalhe) => {
                assert!(
                    detalhe.contains("#55") && detalhe.contains("sereno#8"),
                    "{f}: gate sem a remedição do Sereno: {detalhe}"
                );
            }
            outro => panic!("{f} devia aguardar o SUT, veio {}", outro.rotulo()),
        }
    }
}

#[test]
fn censo_do_cliente_vira_sem_implementacao() {
    let _trava = trava();
    let rodada = executar_rodada(vec![Trilha::CensoCochicho]);
    let t = &rodada.trilhas[0];
    assert_eq!(t.celulas.len(), 19, "{t:?}");
    for c in &t.celulas {
        match &c.resultado {
            Resultado::SemImplementacao(detalhe) => {
                assert!(
                    detalhe.contains("lauda#28"),
                    "{}: fonte sem o ticket da leva: {detalhe}",
                    c.funcao
                );
            }
            outro => panic!(
                "{} devia ser sem implementação (o harness existe, a ausência é do cliente), veio {}",
                c.funcao,
                outro.rotulo()
            ),
        }
    }
}

#[test]
fn prosody_com_websocket_declarado_passa_no_contrato() {
    let _trava = trava();
    let pedido = Pedido {
        dominio: "alfa.test".to_string(),
        cenario: CenarioCertificado::CaBancada,
        capacidades: Capacidades {
            mam: true,
            carbons: true,
            stream_management: true,
            dialback: false,
            websocket: true,
            // Sem direct_tls: a bancada do Prosody não
            // tem s2s em TLS direto (ver o pedido da
            // trilha em src/rodada/cochicho.rs).
            direct_tls: false,
            pep: false,
        },
    };
    let mut d = ProsodyDriver::novo();
    let rel = executar_suite(&mut d, &pedido);
    assert!(
        rel.aprovado(),
        "suíte reprovou: {:?}",
        rel.reprovados().collect::<Vec<_>>()
    );
}

#[test]
fn rodada_cochicho_entra_na_matriz_consolidada() {
    let _trava = trava();
    let raiz = dir_temporaria();
    let sessoes = raiz.join("sessions");
    std::fs::create_dir_all(&sessoes).expect("sessions");
    let rodada = executar_rodada(vec![Trilha::CochichoProsody, Trilha::CensoCochicho]);
    assert_eq!(rodada.codigo_saida(), 0, "{rodada:?}");
    escrever_pacote(
        &rodada,
        &sessoes,
        "2026-12-26",
        "cochicho",
        "runner --trilha c2s:cochicho×prosody --trilha c2s:cochicho-protoxeps",
    )
    .expect("pacote cochicho");
    let entradas =
        consolidar_matriz(&sessoes, &raiz.join("matriz-consolidada.md")).expect("consolida");
    let c1 = entradas
        .iter()
        .find(|e| e.funcao == "C1" && e.trilha == "c2s:cochicho×prosody")
        .expect("C1 do cochicho na matriz");
    assert_eq!(c1.estado, "passa");
    assert_eq!(
        entradas
            .iter()
            .filter(|e| e.trilha == "c2s:cochicho-protoxeps" && e.estado == "sem implementação")
            .count(),
        19
    );
}

fn dir_temporaria() -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "e2e-cochicho-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("relógio")
            .as_nanos()
    ));
    std::fs::create_dir_all(&d).expect("cria dir");
    d
}
