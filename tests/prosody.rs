//! Aceite do ticket #6: a suíte de contrato contra o driver
//! do Prosody, a rodada c2s com o agente validador e a
//! rodada s2s com o peer roteirizado — tudo contra um
//! Prosody 0.12.4 descartável, configurado do zero.

use e2e_xmpp_federation::agente::{Agente, ConfigConexao};
use e2e_xmpp_federation::contrato::executar_suite;
use e2e_xmpp_federation::driver::{Capacidades, CenarioCertificado, Driver, Pedido};
use e2e_xmpp_federation::peer::{CaminhoAutenticacao, ConfigPeer, Peer, Rede, VarianteCert};
use e2e_xmpp_federation::prosody::ProsodyDriver;
use std::sync::{Arc, Mutex};
use std::time::Duration;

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
        // O Prosody 0.12 não oferece s2s em TLS direto; a
        // bancada não declara o que o artefato não tem.
        direct_tls: false,
    }
}

fn pedido() -> Pedido {
    Pedido {
        dominio: "alfa.test".to_string(),
        cenario: CenarioCertificado::CaBancada,
        capacidades: capacidades(),
    }
}

fn cfg_agente(d: &ProsodyDriver, usuario: &str, recurso: &str, sm: bool) -> ConfigConexao {
    let e = d.enderecos().expect("enderecos");
    ConfigConexao {
        host: "127.0.0.1".to_string(),
        porta: e.c2s_starttls.expect("porta c2s"),
        dominio: "alfa.test".to_string(),
        usuario: usuario.to_string(),
        senha: "senha-de-bancada".to_string(),
        recurso: recurso.to_string(),
        ca_der: d.ca_der(),
        sm,
        timeout: Duration::from_secs(10),
    }
}

#[test]
fn suite_de_contrato_contra_o_prosody() {
    let _trava = travar();
    let mut d = ProsodyDriver::novo();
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
    let mut d = ProsodyDriver::novo();
    d.provisionar(&pedido()).expect("provisionar");
    d.criar_conta("alice", "senha-de-bancada").expect("alice");
    d.criar_conta("bob", "senha-de-bancada").expect("bob");

    // C1 + C3: as duas pontas sobem, roster mútuo, presença
    // e mensagem com os dois online.
    let mut alice = Agente::conectar_starttls(&cfg_agente(&d, "alice", "celular", false))
        .expect("alice conecta");
    let mut bob =
        Agente::conectar_starttls(&cfg_agente(&d, "bob", "celular", false)).expect("bob conecta");
    // Presença inicial antes do roster: é ela que destrava a
    // entrega dos pedidos de assinatura no Prosody.
    alice.anunciar_presenca().expect("presenca a");
    bob.anunciar_presenca().expect("presenca b");
    alice.adicionar_roster("bob@alfa.test").expect("roster a");
    bob.esperar_assinatura_de("alice@alfa.test")
        .expect("bob ve assinatura");
    bob.aprovar_assinatura("alice@alfa.test")
        .expect("bob aprova");
    alice
        .esperar_assinatura_de("bob@alfa.test")
        .expect("alice ve volta");
    alice
        .aprovar_assinatura("bob@alfa.test")
        .expect("alice aprova");
    // Com a assinatura de pé, a alice reanuncia: é o
    // reanúncio que o Prosody entrega pro novo assinante
    // (ele sonda, e o cliente de verdade reanuncia).
    alice.anunciar_presenca().expect("presenca pos-roster");
    bob.esperar_presenca("alice@alfa.test", None)
        .expect("bob ve alice");
    alice
        .enviar_mensagem("bob@alfa.test", "rodada prosody um")
        .expect("envia");
    bob.esperar_mensagem("alice@alfa.test", "rodada prosody um")
        .expect("bob recebe");

    // C4: offline — bob sai, alice manda, bob volta e recebe.
    bob.sair().expect("bob sai");
    // O servidor precisa processar o logout: mensagem
    // enviada com a sessão ainda morrendo não cai na caixa
    // offline (corrida real, provada em rodada).
    std::thread::sleep(Duration::from_millis(500));
    alice
        .enviar_mensagem("bob@alfa.test", "guardada no prosody")
        .expect("envia offline");
    let mut bob =
        Agente::conectar_starttls(&cfg_agente(&d, "bob", "celular", false)).expect("bob volta");
    bob.anunciar_presenca().expect("presenca volta");
    bob.esperar_mensagem("alice@alfa.test", "guardada no prosody")
        .expect("bob recebe offline");

    // C5: MAM — o arquivo da conversa responde com a mensagem.
    let arq = bob
        .consultar_arquivo("alice@alfa.test")
        .expect("mam responde");
    assert!(arq.contagem >= 1, "mam vazio: {arq:?}");
    assert!(
        arq.resultados
            .iter()
            .any(|r| r.contains("rodada prosody um")),
        "mam sem a mensagem: {:?}",
        arq.resultados
    );

    // C6: carbons — o segundo recurso da alice recebe cópia.
    let mut alice2 =
        Agente::conectar_starttls(&cfg_agente(&d, "alice", "tablet", false)).expect("alice tablet");
    alice2.ligar_carbons().expect("carbons on");
    // Prioridade menor que a do celular: o Prosody só
    // carbon-copia pros recursos fora da prioridade máxima.
    alice2
        .anunciar_presenca_prioridade(-1)
        .expect("presenca tablet");
    bob.enviar_mensagem("alice@alfa.test", "copia pra familia")
        .expect("bob envia");
    alice2
        .esperar_carbon("copia pra familia")
        .expect("carbon chega");

    // C7: SM — queda sem adeus e retomada sem reenvio.
    // O `h` do XEP-0198 conta o que a cliente RECEBEU do
    // servidor: quem confirma stanza que o servidor não
    // mandou tem o token de retomada revogado (o Prosody
    // real derruba a sessão; o falso da bancada tolerava).
    let mut sm = Agente::conectar_starttls(&cfg_agente(&d, "alice", "sm", true)).expect("alice sm");
    let previd = sm.previd().expect("previd").to_string();
    bob.enviar_mensagem("alice@alfa.test/sm", "sobrevive a queda")
        .expect("bob envia");
    sm.esperar_mensagem("bob@alfa.test", "sobrevive a queda")
        .expect("alice recebe na sessao sm");
    sm.confirmar_ate(1).expect("confirma a recebida");
    sm.derrubar_sem_adeus();
    // O servidor precisa notar a queda pra hibernar a
    // sessão: retomar antes disso é item-not-found de
    // verdade (corrida real de cliente, provada no log).
    std::thread::sleep(Duration::from_millis(600));
    let retomada =
        Agente::retomar(&cfg_agente(&d, "alice", "sm", true), &previd, 1).expect("retoma");
    assert!(
        retomada.stanzas_reenviadas().is_empty(),
        "reenviou: {:?}",
        retomada.stanzas_reenviadas()
    );

    // C2: TLS direto na porta legacy_ssl.
    let mut direta = {
        let mut c = cfg_agente(&d, "alice", "direto", false);
        c.porta = d
            .enderecos()
            .expect("enderecos")
            .c2s_direct_tls
            .expect("porta direta");
        Agente::conectar_tls_direto(&c).expect("tls direto")
    };
    direta.sair().expect("sai direto");

    alice.sair().expect("alice sai");
    bob.sair().expect("bob sai");
    let prova = d.desmontar().expect("desmontar");
    assert!(prova.completa(), "prova incompleta: {prova:?}");
}

#[test]
fn presenca_com_prioridade_visivel_pra_terceira_conta() {
    // Asserção discriminante pro mutante que escapou na
    // rodada de mutação interrompida do #6: trocar o corpo
    // de `anunciar_presenca_prioridade` por `Ok(())` não
    // quebrava a rodada c2s — sem anunciar, o recurso do
    // tablet continuava fora da prioridade máxima e o
    // carbon chegava do mesmo jeito. Quem discrimina é a
    // terceira conta: quem assina a alice enxerga a
    // presença de cada recurso dela, e a do tablet só
    // existe — com a prioridade certa — se o anúncio saiu
    // de verdade.
    let _trava = travar();
    let mut d = ProsodyDriver::novo();
    d.provisionar(&pedido()).expect("provisionar");
    d.criar_conta("alice", "senha-de-bancada").expect("alice");
    d.criar_conta("carol", "senha-de-bancada").expect("carol");

    let mut alice = Agente::conectar_starttls(&cfg_agente(&d, "alice", "celular", false))
        .expect("alice conecta");
    alice.anunciar_presenca().expect("presenca celular");
    let mut alice2 =
        Agente::conectar_starttls(&cfg_agente(&d, "alice", "tablet", false)).expect("alice tablet");
    alice2
        .anunciar_presenca_prioridade(-1)
        .expect("presenca tablet");

    // A terceira conta entra e assina a alice depois dos
    // anúncios: é a observadora que não participa da
    // conversa nem recebe carbon.
    let mut carol = Agente::conectar_starttls(&cfg_agente(&d, "carol", "celular", false))
        .expect("carol conecta");
    carol.anunciar_presenca().expect("presenca carol");
    carol
        .adicionar_roster("alice@alfa.test")
        .expect("roster carol");
    alice
        .esperar_assinatura_de("carol@alfa.test")
        .expect("alice ve assinatura");
    alice
        .aprovar_assinatura("carol@alfa.test")
        .expect("alice aprova");
    // Como clientes de verdade respondendo à sonda do
    // servidor: os dois recursos reanunciam depois da
    // aprovação da assinatura.
    alice.anunciar_presenca().expect("reanuncio celular");
    alice2
        .anunciar_presenca_prioridade(-1)
        .expect("reanuncio tablet");

    // A carol coleta as presenças da alice até a do tablet
    // aparecer; com o anúncio trocado por `Ok(())`, ela
    // nunca chega e a espera estoura o prazo.
    let mut do_tablet = None;
    for _ in 0..4 {
        let p = carol
            .esperar_presenca("alice@alfa.test", None)
            .expect("presenca da alice");
        if p.contains("alice@alfa.test/tablet") {
            do_tablet = Some(p);
            break;
        }
    }
    let p = do_tablet.expect("a presenca do tablet devia chegar na terceira conta");
    assert!(
        p.contains("<priority>-1</priority>"),
        "prioridade do tablet errada: {p}"
    );

    alice.sair().expect("alice sai");
    alice2.sair().expect("tablet sai");
    carol.sair().expect("carol sai");
    let prova = d.desmontar().expect("desmontar");
    assert!(prova.completa(), "prova incompleta: {prova:?}");
}

#[test]
fn rodada_s2s_external_com_o_peer() {
    let _trava = travar();
    let rede: Arc<Rede> = Rede::nova();
    let mut d = ProsodyDriver::da_rede(&rede);
    d.provisionar(&pedido()).expect("provisionar");
    d.criar_conta("alice", "senha-de-bancada").expect("alice");
    let porta_s2s = d.enderecos().expect("enderecos").s2s_starttls.expect("s2s");

    let beta = Peer::subir(
        ConfigPeer {
            dominio: "beta.test".to_string(),
            dominios: vec!["beta.test".to_string()],
            segredo_dialback: "segredo-da-instalacao-beta.test".to_string(),
            variante: VarianteCert::Completo,
            segura: false,
            oferecer_external: true,
            registrar_na_rede: true,
            timeout: Duration::from_secs(8),
        },
        rede.clone(),
    )
    .expect("peer sobe");

    let sessao = beta
        .conectar_em("127.0.0.1", porta_s2s, "alfa.test")
        .expect("conecta no prosody");
    assert_eq!(
        sessao.caminho(),
        CaminhoAutenticacao::Externo,
        "a federacao com o prosody devia ser EXTERNAL"
    );
    sessao
        .enviar_mensagem("alice@alfa.test", "federacao real no prosody")
        .expect("envia");

    let mut alice = Agente::conectar_starttls(&cfg_agente(&d, "alice", "celular", false))
        .expect("alice conecta");
    alice.anunciar_presenca().expect("presenca");
    alice
        .esperar_mensagem("bancada@beta.test", "federacao real no prosody")
        .expect("alice recebe da federacao");
    alice.sair().expect("alice sai");

    drop(beta);
    let prova = d.desmontar().expect("desmontar");
    assert!(prova.completa(), "prova incompleta: {prova:?}");
}
