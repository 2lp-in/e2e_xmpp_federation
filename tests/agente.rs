//! Aceite do agente validador (ticket #3): a coreografia c2s
//! da SPEC-001 (C1–C8) contra o servidor falso roteirizado em
//! processo, e as sabotagens nomeadas aparecendo como falha
//! do passo certo.

#[path = "agente/servidor_falso.rs"]
mod servidor_falso;

use std::time::Duration;

use e2e_xmpp_federation::agente::{Agente, ConfigConexao, ErroAgente};
use servidor_falso::{Bancada, Sabotagem};

const SENHA_A: &str = "senha-de-bancada-a";
const SENHA_B: &str = "senha-de-bancada-b";

fn bancada(sabotagem: Option<Sabotagem>) -> Bancada {
    Bancada::subir(
        "alfa.test",
        &[("alice", SENHA_A), ("bob", SENHA_B)],
        sabotagem,
    )
}

fn cfg(
    b: &Bancada,
    porta: u16,
    usuario: &str,
    senha: &str,
    recurso: &str,
    sm: bool,
) -> ConfigConexao {
    ConfigConexao {
        host: "127.0.0.1".to_string(),
        porta,
        dominio: "alfa.test".to_string(),
        usuario: usuario.to_string(),
        senha: senha.to_string(),
        recurso: recurso.to_string(),
        ca_der: b.ca_der.clone(),
        sm,
        timeout: Duration::from_secs(5),
    }
}

/// Alice e Bob entram, se assinam mutuamente e anunciam presença.
fn par_assinado(b: &Bancada) -> (Agente, Agente) {
    let mut alice =
        Agente::conectar_starttls(&cfg(b, b.porta_starttls, "alice", SENHA_A, "celular", true))
            .expect("login alice");
    let mut bob =
        Agente::conectar_starttls(&cfg(b, b.porta_starttls, "bob", SENHA_B, "celular", true))
            .expect("login bob");
    alice
        .adicionar_roster("bob@alfa.test")
        .expect("roster alice");
    bob.esperar_assinatura_de("alice@alfa.test")
        .expect("bob vê subscribe");
    bob.aprovar_assinatura("alice@alfa.test")
        .expect("bob aprova");
    alice
        .esperar_assinatura_de("bob@alfa.test")
        .expect("alice vê subscribe de volta");
    alice
        .aprovar_assinatura("bob@alfa.test")
        .expect("alice aprova");
    alice.anunciar_presenca().expect("presença alice");
    bob.anunciar_presenca().expect("presença bob");
    alice
        .esperar_presenca("bob@alfa.test/celular", None)
        .expect("alice vê bob");
    bob.esperar_presenca("alice@alfa.test/celular", None)
        .expect("bob vê alice");
    (alice, bob)
}

#[test]
fn c1_login_starttls_com_scram_e_bind() {
    let b = bancada(None);
    let a = Agente::conectar_starttls(&cfg(
        &b,
        b.porta_starttls,
        "alice",
        SENHA_A,
        "celular",
        false,
    ))
    .expect("login");
    assert_eq!(a.jid(), "alice@alfa.test/celular");
}

#[test]
fn c2_login_tls_direto() {
    let b = bancada(None);
    let a =
        Agente::conectar_tls_direto(&cfg(&b, b.porta_direta, "alice", SENHA_A, "tablet", false))
            .expect("login direto");
    assert_eq!(a.jid(), "alice@alfa.test/tablet");
}

#[test]
fn senha_errada_e_recusada_no_sasl() {
    let b = bancada(None);
    let e = Agente::conectar_starttls(&cfg(
        &b,
        b.porta_starttls,
        "alice",
        "senha-errada",
        "celular",
        false,
    ))
    .unwrap_err();
    assert_eq!(e.codigo(), "ERR_SASL");
}

#[test]
fn c3_a_c5_roster_presenca_mensagem_e_offline() {
    let b = bancada(None);
    let (mut alice, mut bob) = par_assinado(&b);

    // C4: mensagem ida e volta, from completo conferido.
    alice
        .enviar_mensagem("bob@alfa.test", "oi bob")
        .expect("alice manda");
    let m = bob
        .esperar_mensagem("alice@alfa.test/celular", "oi bob")
        .expect("bob recebe");
    assert!(m.contains("oi bob"));
    bob.enviar_mensagem("alice@alfa.test", "oi alice")
        .expect("bob responde");
    alice
        .esperar_mensagem("bob@alfa.test/celular", "oi alice")
        .expect("alice recebe");

    // C5: bob sai, alice manda, bob volta e recebe uma vez só.
    bob.sair().expect("bob sai");
    alice
        .esperar_presenca("bob@alfa.test/celular", Some("unavailable"))
        .expect("alice vê bob sair");
    alice
        .enviar_mensagem("bob@alfa.test", "enquanto voce fora")
        .expect("alice manda offline");
    let mut bob2 =
        Agente::conectar_starttls(&cfg(&b, b.porta_starttls, "bob", SENHA_B, "celular", true))
            .expect("bob volta");
    bob2.anunciar_presenca().expect("presença bob2");
    bob2.esperar_mensagem("alice@alfa.test/celular", "enquanto voce fora")
        .expect("bob recebe a offline uma vez");
    let e = bob2.esperar_mensagem("alice@alfa.test/celular", "enquanto voce fora");
    assert!(e.is_err(), "a offline não pode duplicar: {e:?}");
}

#[test]
fn c6_mam_devolve_a_conversa() {
    let b = bancada(None);
    let (mut alice, mut bob) = par_assinado(&b);
    alice.enviar_mensagem("bob@alfa.test", "primeira").unwrap();
    bob.esperar_mensagem("alice@alfa.test/celular", "primeira")
        .unwrap();
    bob.enviar_mensagem("alice@alfa.test", "segunda").unwrap();
    alice
        .esperar_mensagem("bob@alfa.test/celular", "segunda")
        .unwrap();

    let mut tablet =
        Agente::conectar_tls_direto(&cfg(&b, b.porta_direta, "alice", SENHA_A, "tablet", false))
            .expect("tablet entra");
    let arquivo = tablet
        .consultar_arquivo("bob@alfa.test")
        .expect("consulta mam");
    assert_eq!(arquivo.contagem, 2, "arquivo: {:?}", arquivo.resultados);
    let tudo = arquivo.resultados.join("\n");
    assert!(tudo.contains("primeira") && tudo.contains("segunda"));
    assert!(tudo.contains("<forwarded") && tudo.contains("<delay"));
}

#[test]
fn c7_carbons_espelham_pro_segundo_recurso() {
    let b = bancada(None);
    let (mut alice, mut bob) = par_assinado(&b);
    let mut tablet =
        Agente::conectar_tls_direto(&cfg(&b, b.porta_direta, "alice", SENHA_A, "tablet", false))
            .expect("tablet entra");
    tablet.ligar_carbons().expect("carbons ligados");

    bob.enviar_mensagem("alice@alfa.test/celular", "pra voce")
        .unwrap();
    alice
        .esperar_mensagem("bob@alfa.test/celular", "pra voce")
        .unwrap();
    let copia = tablet.esperar_carbon("pra voce").expect("cópia received");
    assert!(copia.contains("<received"), "carbon: {copia}");

    alice
        .enviar_mensagem("bob@alfa.test", "resposta da alice")
        .unwrap();
    bob.esperar_mensagem("alice@alfa.test/celular", "resposta da alice")
        .unwrap();
    let copia = tablet
        .esperar_carbon("resposta da alice")
        .expect("cópia sent");
    assert!(copia.contains("<sent"), "carbon: {copia}");
}

#[test]
fn c8_queda_e_retomada_reenvia_so_a_nao_confirmada() {
    let b = bancada(None);
    let (mut alice, mut bob) = par_assinado(&b);
    alice
        .enviar_mensagem("bob@alfa.test", "confirmada")
        .unwrap();
    bob.esperar_mensagem("alice@alfa.test/celular", "confirmada")
        .unwrap();
    alice.enviar_mensagem("bob@alfa.test", "pendurada").unwrap();
    bob.esperar_mensagem("alice@alfa.test/celular", "pendurada")
        .unwrap();

    // Bob confirma a primeira (h=1) e cai sem adeus com a
    // segunda pendurada: na retomada, só ela volta.
    bob.confirmar_ate(1).expect("bob confirma h=1");
    let previd = bob.previd().expect("previd guardado").to_string();
    bob.derrubar_sem_adeus();
    let mut bob2 = Agente::retomar(
        &cfg(&b, b.porta_starttls, "bob", SENHA_B, "celular", true),
        &previd,
        1,
    )
    .expect("retomada");
    let reenviadas = bob2.stanzas_reenviadas();
    assert_eq!(reenviadas.len(), 1, "reenviadas: {reenviadas:?}");
    assert!(reenviadas[0].contains("pendurada"));
    bob2.anunciar_presenca().expect("sessão retomada viva");
}

#[test]
fn sabotagem_scram_aparece_como_erro_sasl() {
    let b = bancada(Some(Sabotagem::ScramAssinaturaErrada));
    let e = Agente::conectar_starttls(&cfg(
        &b,
        b.porta_starttls,
        "alice",
        SENHA_A,
        "celular",
        false,
    ))
    .unwrap_err();
    assert_eq!(e.codigo(), "ERR_SASL", "erro: {e}");
}

#[test]
fn sabotagem_mam_sem_fin_aparece_no_passo_mam() {
    let b = bancada(Some(Sabotagem::MamSemFin));
    let (mut alice, mut bob) = par_assinado(&b);
    alice
        .enviar_mensagem("bob@alfa.test", "arquiva isto")
        .unwrap();
    bob.esperar_mensagem("alice@alfa.test/celular", "arquiva isto")
        .unwrap();
    let e: ErroAgente = alice.consultar_arquivo("bob@alfa.test").unwrap_err();
    assert_eq!(e.passo(), "C6");
}

#[test]
fn sabotagem_bind_aparece_no_passo_bind() {
    let b = bancada(Some(Sabotagem::BindRecusado));
    let e = Agente::conectar_starttls(&cfg(
        &b,
        b.porta_starttls,
        "alice",
        SENHA_A,
        "celular",
        false,
    ))
    .unwrap_err();
    assert_eq!(e.passo(), "C1");
    assert_eq!(e.codigo(), "ERR_BIND");
}

#[test]
fn sabotagem_retomada_aparece_no_passo_c8() {
    let b = bancada(Some(Sabotagem::RetomadaPerdida));
    let (_alice, mut bob) = par_assinado(&b);
    let previd = bob.previd().expect("previd").to_string();
    bob.derrubar_sem_adeus();
    let e = Agente::retomar(
        &cfg(&b, b.porta_starttls, "bob", SENHA_B, "celular", true),
        &previd,
        0,
    )
    .unwrap_err();
    assert_eq!(e.passo(), "C8");
    assert_eq!(e.codigo(), "ERR_SM");
}

// — Testes de discriminação (fase 7): cada espera tem que
// recusar o que casa só pela metade, e os atos têm que ter
// efeito observável, não só retorno Ok. —

#[test]
fn mensagem_de_outro_remetente_ou_outro_corpo_nao_casa() {
    let b = bancada(None);
    let (mut alice, mut bob) = par_assinado(&b);
    bob.enviar_mensagem("alice@alfa.test", "corpo alvo")
        .unwrap();
    // Corpo certo, remetente errado: não casa.
    let e = alice
        .esperar_mensagem("alice@alfa.test/celular", "corpo alvo")
        .unwrap_err();
    assert_eq!(e.codigo(), "ERR_TIMEOUT_PASSO", "erro: {e}");
    // Remetente certo, corpo errado: não casa.
    let e = alice
        .esperar_mensagem("bob@alfa.test/celular", "corpo que nao veio")
        .unwrap_err();
    assert_eq!(e.codigo(), "ERR_TIMEOUT_PASSO", "erro: {e}");
    // E a mensagem certa continua lá pra espera certa.
    alice
        .esperar_mensagem("bob@alfa.test/celular", "corpo alvo")
        .expect("a certa casa");
}

#[test]
fn presenca_sem_o_tipo_pedido_nao_casa() {
    let b = bancada(None);
    let (mut alice, mut bob) = par_assinado(&b);
    // Presença comum do Bob chega de novo; a espera por
    // 'unavailable' não pode se saciar com ela.
    bob.anunciar_presenca().unwrap();
    let e = alice
        .esperar_presenca("bob@alfa.test/celular", Some("unavailable"))
        .unwrap_err();
    assert_eq!(e.codigo(), "ERR_TIMEOUT_PASSO", "erro: {e}");
}

#[test]
fn subscribed_nao_e_pedido_de_assinatura() {
    let b = bancada(None);
    let (mut alice, _bob) = par_assinado(&b);
    // Da coreografia de assinatura restou na caixa da Alice
    // um 'subscribed' do Bob: ele não é um 'subscribe' novo.
    let e = alice.esperar_assinatura_de("bob@alfa.test").unwrap_err();
    assert_eq!(e.codigo(), "ERR_TIMEOUT_PASSO", "erro: {e}");
}

#[test]
fn mam_nao_confunde_mensagem_solta_com_resultado() {
    let b = bancada(None);
    let (mut alice, mut bob) = par_assinado(&b);
    alice
        .enviar_mensagem("bob@alfa.test", "conversa um")
        .unwrap();
    bob.esperar_mensagem("alice@alfa.test/celular", "conversa um")
        .unwrap();
    // Mensagem que a Alice ainda não leu fica na caixa dela
    // durante a consulta: não é resultado de arquivo. A
    // espera garante que ela pousou (o servidor arquiva
    // antes de entregar, então o arquivo já a contém).
    bob.enviar_mensagem("alice@alfa.test", "solta na caixa")
        .unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let arquivo = alice.consultar_arquivo("bob@alfa.test").expect("consulta");
    assert_eq!(arquivo.resultados.len(), arquivo.contagem);
    assert!(
        arquivo.resultados.iter().all(|r| r.contains("<result")),
        "resultados: {:?}",
        arquivo.resultados
    );
    assert_eq!(arquivo.contagem, 2, "as duas trocas arquivadas");
}

#[test]
fn confirmar_ate_vale_quando_a_retomada_declara_menos() {
    let b = bancada(None);
    let (mut alice, mut bob) = par_assinado(&b);
    alice.enviar_mensagem("bob@alfa.test", "uma").unwrap();
    bob.esperar_mensagem("alice@alfa.test/celular", "uma")
        .unwrap();
    alice.enviar_mensagem("bob@alfa.test", "duas").unwrap();
    bob.esperar_mensagem("alice@alfa.test/celular", "duas")
        .unwrap();
    // Bob confirmou as duas; mesmo declarando h=1 na
    // retomada, nada volta: o servidor já drenou pelo <a>.
    bob.confirmar_ate(2).expect("confirma as duas");
    let previd = bob.previd().expect("previd").to_string();
    bob.derrubar_sem_adeus();
    let bob2 = Agente::retomar(
        &cfg(&b, b.porta_starttls, "bob", SENHA_B, "celular", true),
        &previd,
        1,
    )
    .expect("retomada");
    assert_eq!(bob2.stanzas_reenviadas().len(), 0);
}

#[test]
fn derrubar_sem_adeus_corta_mesmo_a_conexao() {
    let b = bancada(None);
    let (mut alice, mut bob) = par_assinado(&b);
    bob.derrubar_sem_adeus();
    alice
        .enviar_mensagem("bob@alfa.test", "depois da queda")
        .unwrap();
    let e = bob
        .esperar_mensagem("alice@alfa.test/celular", "depois da queda")
        .unwrap_err();
    assert_eq!(e.codigo(), "ERR_CONEXAO", "erro: {e}");
}

#[test]
fn erro_se_descreve_com_codigo_e_passo_e_agente_com_jid() {
    let b = bancada(None);
    let e = Agente::conectar_starttls(&cfg(
        &b,
        b.porta_starttls,
        "alice",
        "senha-errada",
        "celular",
        false,
    ))
    .unwrap_err();
    let texto = format!("{e}");
    assert!(texto.contains("ERR_SASL"), "{texto}");
    assert!(texto.contains("C1"), "{texto}");
    assert_eq!(e.passo(), "C1");
    assert!(
        e.evidencia().contains("SASL"),
        "evidência: {}",
        e.evidencia()
    );
    let (alice, _bob) = par_assinado(&b);
    let dbg = format!("{alice:?}");
    assert!(dbg.contains("alice@alfa.test/celular"), "{dbg}");
}
