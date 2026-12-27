//! Aceite do ticket #9: a suíte de contrato contra o
//! driver do Burburinho, a rodada c2s com o agente
//! validador e a rodada s2s com o peer roteirizado —
//! tudo contra um Burburinho descartável, construído do
//! commit registrado e configurado do zero pela bancada.
//!
//! Desde o ticket #10, as rodadas moram na biblioteca
//! (`rodada::c2s::burburinho`, `rodada::s2s::burburinho`)
//! e os testes daqui cobram o placar célula a célula —
//! a mesma coreografia que o binário `runner` executa,
//! com as divergências nomeadas (burburinho#67 no item
//! disco da suíte, burburinho#68 no C7) guardadas aqui.

use e2e_xmpp_federation::burburinho::BurburinhoDriver;
use e2e_xmpp_federation::contrato::executar_suite;
use e2e_xmpp_federation::driver::{Capacidades, CenarioCertificado, Pedido};
use e2e_xmpp_federation::rodada::{Celula, Resultado, TrilhaResultado};
use std::sync::Mutex;

/// Os testes deste arquivo sobem o servidor sob teste e
/// dividem a máquina (e a porta do DNS de bancada): rodam
/// um de cada vez, travados nesta mutex, como os do
/// Prosody.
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
        // O Burburinho serve Direct TLS nas duas pontas
        // (c2s 5223, s2s 5270 no desenho dele).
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
fn suite_de_contrato_contra_o_burburinho() {
    let _trava = travar();
    let mut d = BurburinhoDriver::novo();
    let rel = executar_suite(&mut d, &pedido());
    // Divergência nomeada com guarda — burburinho#67: o
    // resultado de disco#info pro próprio domínio sai sem
    // o atributo `from` (RFC 6120 §8.1.2.1), então o
    // anúncio cru não contém o domínio e o item `disco`
    // reprova SÓ por isso. A guarda quebra nos dois
    // sentidos: se o item passar (o SUT corrigiu), este
    // teste reprova até a guarda sair; se reprovar por
    // outro motivo (a evidência muda de forma), também.
    let reprovados: Vec<_> = rel.reprovados().collect();
    assert_eq!(
        reprovados,
        vec![e2e_xmpp_federation::contrato::ITEM_DISCO],
        "a suíte devia reprovar SÓ no item disco (divergência do burburinho#67); reprovados: {reprovados:?}"
    );
    let ev = match rel.resultado(e2e_xmpp_federation::contrato::ITEM_DISCO) {
        Some(Err(ev)) => ev.clone(),
        outro => panic!("item disco devia estar reprovado com evidência: {outro:?}"),
    };
    assert!(
        ev.contains("identity") && !ev.contains("alfa.test"),
        "a reprovação do disco mudou de forma — a divergência do burburinho#67 não é mais esta: {ev}"
    );
    println!(
        "divergência nomeada: item disco reprova pelo burburinho#67 (resultado de disco sem from): {ev}"
    );
    // O artefato é um commit, e ele fica registrado.
    let commit = d.commit_sob_teste().expect("commit registrado");
    assert_eq!(commit.len(), 40, "commit sem forma de sha1: {commit}");
    assert!(commit.chars().all(|c| c.is_ascii_hexdigit()));
}

#[test]
fn rodada_c2s_com_o_agente_validador() {
    let _trava = travar();
    let t = e2e_xmpp_federation::rodada::c2s::burburinho();
    // O placar do C1, sem maquiagem: quantas tentativas
    // cada login STARTTLS levou nesta rodada (a corrida
    // do burburinho#65 aparece na evidência quando
    // aparece).
    println!("C1: {}", celula(&t, "C1").evidencia);
    for f in ["C1", "C2", "C3", "C4", "C5", "C6", "C8"] {
        assert_passa(&t, f);
    }
    // Divergência nomeada com guarda — burburinho#68: o
    // C7-chegada é a célula de divergência, com o ticket
    // nomeado; a guarda mora no roteiro da biblioteca (o
    // original no recurso de prioridade −1 e a ausência
    // do `received` são cobrados lá dentro — qualquer
    // outra forma vira falha, não divergência).
    match celula(&t, "C7").resultado {
        Resultado::Divergencia { ticket, .. } => {
            assert_eq!(ticket, "burburinho#68");
            println!(
                "divergência nomeada: C7-chegada pelo burburinho#68 (original entregue ao recurso de prioridade −1, sem cópia received)"
            );
        }
        outro => panic!("C7 devia ser a divergência do burburinho#68: {outro:?}"),
    }
    assert!(
        t.desmontagem.is_some(),
        "a rodada devia desmontar com prova"
    );
}

#[test]
fn rodada_s2s_com_o_peer() {
    let _trava = travar();
    let t = e2e_xmpp_federation::rodada::s2s::burburinho();
    // S2 EXTERNAL ida e volta, S1 disco pela via, S4 o
    // par estilo Let's Encrypt (regressão do
    // burburinho#50) e S6 o dialback sem certificado
    // confiável.
    for f in ["S1", "S2", "S4", "S6"] {
        assert_passa(&t, f);
    }
    assert!(
        t.desmontagem.is_some(),
        "a rodada devia desmontar com prova"
    );
}
