//! Aceite do ticket #6: a suíte de contrato contra o driver
//! do Prosody, a rodada c2s com o agente validador e a
//! rodada s2s com o peer roteirizado — tudo contra um
//! Prosody 0.12.4 descartável, configurado do zero.
//!
//! Desde o ticket #10, as rodadas moram na biblioteca
//! (`rodada::c2s::prosody`, `rodada::s2s::prosody`) e os
//! testes daqui cobram o placar célula a célula — a mesma
//! coreografia que o binário `runner` executa.

use e2e_xmpp_federation::agente::{Agente, ConfigConexao};
use e2e_xmpp_federation::contrato::executar_suite;
use e2e_xmpp_federation::driver::{Capacidades, CenarioCertificado, Driver, Pedido};
use e2e_xmpp_federation::prosody::ProsodyDriver;
use e2e_xmpp_federation::rodada::{Celula, Resultado, TrilhaResultado};
use std::sync::Mutex;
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
    let t = e2e_xmpp_federation::rodada::c2s::prosody();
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
fn config_de_bancada_declara_run_as_root() {
    // Regressão do ticket #21: a bancada roda como root
    // e, sem `run_as_root = true` na config gerada, o
    // `mod_posix` do Prosody pinado recusa root no meio
    // da carga — a recusa pode quebrar no shutdown e a
    // subida fica pela metade, sem daemonizar e sem
    // pidfile. O teste lê a config da instância viva e
    // cobra a declaração, e confere o pidfile escrito: é
    // a forma observável da subida inteira.
    let _trava = travar();
    let mut d = ProsodyDriver::novo();
    d.provisionar(&pedido()).expect("provisionar");

    let prefixo = format!("e2e-prosody-{}-", std::process::id());
    let mut configs = Vec::new();
    for entrada in std::fs::read_dir(std::env::temp_dir()).expect("temp") {
        let entrada = entrada.expect("entrada");
        let nome = entrada.file_name().to_string_lossy().into_owned();
        if nome.starts_with(&prefixo) {
            configs.push(entrada.path().join("prosody.cfg.lua"));
        }
    }
    assert_eq!(configs.len(), 1, "uma instância viva: {configs:?}");
    let texto = std::fs::read_to_string(&configs[0]).expect("config da instância");
    assert!(
        texto.contains("run_as_root = true"),
        "config de bancada sem run_as_root (ticket #21): {texto}"
    );
    let pidfile = configs[0].with_file_name("prosody.pid");
    let pid = std::fs::read_to_string(&pidfile)
        .unwrap_or_else(|e| panic!("pidfile da instância ({pidfile:?}): {e}"))
        .trim()
        .to_string();
    assert!(!pid.is_empty(), "pidfile vazio");

    let prova = d.desmontar().expect("desmontar");
    assert!(prova.completa(), "prova incompleta: {prova:?}");
}

#[test]
fn rodada_s2s_external_com_o_peer() {
    let _trava = travar();
    let t = e2e_xmpp_federation::rodada::s2s::prosody();
    assert_passa(&t, "S2");
    assert!(
        t.desmontagem.is_some(),
        "a rodada devia desmontar com prova"
    );
}
