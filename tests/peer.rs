//! Aceite do peer s2s roteirizado (ticket #4): os cenários
//! de autenticação entre servidores da SPEC-001 contra o
//! contraparte roteirizado (outro Peer), incluindo a
//! regressão do burburinho#50 (certificado estilo Let's
//! Encrypt) e a recusa nomeada sob `s2s_segura`.

use std::sync::Arc;
use std::time::Duration;

use e2e_xmpp_federation::peer::{CaminhoAutenticacao, ConfigPeer, Peer, Rede, VarianteCert};

fn cfg(dominio: &str, variante: VarianteCert) -> ConfigPeer {
    ConfigPeer {
        dominio: dominio.to_string(),
        dominios: vec![dominio.to_string()],
        segredo_dialback: format!("segredo-da-instalacao-{dominio}"),
        variante,
        segura: false,
        oferecer_external: true,
        registrar_na_rede: true,
        timeout: Duration::from_secs(8),
    }
}

fn par(va: VarianteCert, vb: VarianteCert) -> (Peer, Peer) {
    let rede = Rede::nova();
    let a = Peer::subir(cfg("alfa.test", va), rede.clone()).expect("peer alfa");
    let b = Peer::subir(cfg("beta.test", vb), rede).expect("peer beta");
    (a, b)
}

#[test]
fn external_nos_dois_sentidos_com_certificado_completo() {
    let (a, b) = par(VarianteCert::Completo, VarianteCert::Completo);
    let sab = a.conectar("beta.test").expect("alfa conecta em beta");
    assert_eq!(sab.caminho(), CaminhoAutenticacao::Externo);
    let sba = b.conectar("alfa.test").expect("beta conecta em alfa");
    assert_eq!(sba.caminho(), CaminhoAutenticacao::Externo);
    assert_eq!(
        b.caminho_com("alfa.test"),
        Some(CaminhoAutenticacao::Externo)
    );
    assert_eq!(
        a.caminho_com("beta.test"),
        Some(CaminhoAutenticacao::Externo)
    );
}

#[test]
fn external_aceita_certificado_estilo_lets_encrypt() {
    // A regressão do burburinho#50: certificado válido pro
    // domínio, emitido pela CA, mas só com EKU serverAuth —
    // quem recebe não pode exigir clientAuth dele.
    let (a, b) = par(VarianteCert::EstiloLetsEncrypt, VarianteCert::Completo);
    let s = a.conectar("beta.test").expect("EXTERNAL com cert LE");
    assert_eq!(s.caminho(), CaminhoAutenticacao::Externo);
    assert_eq!(
        b.caminho_com("alfa.test"),
        Some(CaminhoAutenticacao::Externo)
    );
}

#[test]
fn certificado_nao_confiavel_sob_segura_e_recusa_nomeada() {
    let rede = Rede::nova();
    let mut ca = cfg("alfa.test", VarianteCert::NaoConfiavel);
    ca.segura = true;
    let a = Peer::subir(ca, rede.clone()).expect("peer alfa");
    let mut cb = cfg("beta.test", VarianteCert::Completo);
    cb.segura = true;
    let _b = Peer::subir(cb, rede).expect("peer beta");
    let e = a.conectar("beta.test").unwrap_err();
    assert_eq!(e.codigo(), "ERR_S2S_CERT", "erro: {e}");
    // E nenhum stream ficou de pé entre os dois.
    assert_eq!(a.caminho_com("beta.test"), None);
}

#[test]
fn dialback_completo_registra_caminho_dialback() {
    let rede = Rede::nova();
    let mut ca = cfg("alfa.test", VarianteCert::Completo);
    ca.oferecer_external = false;
    let a = Peer::subir(ca, rede.clone()).expect("peer alfa");
    let mut cb = cfg("beta.test", VarianteCert::Completo);
    cb.oferecer_external = false;
    let b = Peer::subir(cb, rede).expect("peer beta");
    let s = a.conectar("beta.test").expect("dialback conecta");
    assert_eq!(s.caminho(), CaminhoAutenticacao::Dialback);
    assert_eq!(
        b.caminho_com("alfa.test"),
        Some(CaminhoAutenticacao::Dialback)
    );
    // Depois do valid, stanza cruza.
    s.enviar_mensagem("maria@beta.test", "chegou pelo dialback")
        .expect("envia");
    let m = b
        .esperar_mensagem_de("alfa.test", "chegou pelo dialback")
        .expect("beta recebe");
    assert!(m.contains("chegou pelo dialback"), "{m}");
}

#[test]
fn dialback_com_chave_errada_e_invalido() {
    let rede = Rede::nova();
    let a = Peer::subir(cfg("alfa.test", VarianteCert::Completo), rede.clone())
        .expect("peer alfa legitimo");
    let _ = &a;
    let mut cb = cfg("beta.test", VarianteCert::Completo);
    cb.oferecer_external = false;
    let b = Peer::subir(cb, rede.clone()).expect("peer beta");
    // Um impostor se diz alfa.test, com outro segredo, sem
    // se registrar na rede: a verificação vai ao alfa de
    // verdade e a chave não confere.
    let mut cr = cfg("alfa.test", VarianteCert::Completo);
    cr.segredo_dialback = "segredo-de-outra-instalacao".to_string();
    cr.oferecer_external = false;
    cr.registrar_na_rede = false;
    let r = Peer::subir(cr, rede).expect("peer impostor");
    let e = r
        .conectar_em("127.0.0.1", b.porta_starttls(), "beta.test")
        .unwrap_err();
    assert_eq!(e.codigo(), "ERR_S2S_DIALBACK", "erro: {e}");
    assert_eq!(b.caminho_com("alfa.test"), None);
}

#[test]
fn mensagem_presenca_e_disco_cruzam_a_fronteira() {
    let (a, b) = par(VarianteCert::Completo, VarianteCert::Completo);
    let sab = a.conectar("beta.test").expect("conecta");
    sab.enviar_mensagem("maria@beta.test", "oi do alfa")
        .expect("mensagem vai");
    b.esperar_mensagem_de("alfa.test", "oi do alfa")
        .expect("beta recebe");
    sab.enviar_presenca().expect("presença vai");
    b.esperar_presenca_de("alfa.test")
        .expect("beta vê presença");

    // O sentido contrário reaproveita a fronteira.
    let caminho = b
        .enviar_mensagem("joao@alfa.test", "resposta do beta")
        .expect("beta responde");
    assert_eq!(caminho, CaminhoAutenticacao::Externo);
    a.esperar_mensagem_de("beta.test", "resposta do beta")
        .expect("alfa recebe");

    let info = sab
        .consultar_disco("beta.test", "info")
        .expect("disco info");
    assert!(info.contains("identity"), "info: {info}");
    let items = sab
        .consultar_disco("beta.test", "items")
        .expect("disco items");
    assert!(items.contains("beta.test"), "items: {items}");
}

#[test]
fn host_unknown_para_dominio_nao_servido() {
    let (a, b) = par(VarianteCert::Completo, VarianteCert::Completo);
    // O stream se abre pedindo um domínio que o beta não
    // serve: a recusa vem nomeada no erro de stream.
    let e = a
        .conectar_em("127.0.0.1", b.porta_starttls(), "fantasma.test")
        .unwrap_err();
    assert_eq!(e.condicao(), Some("host-unknown"), "erro: {e}");
}

#[test]
fn remote_server_not_found_para_dominio_sem_rota() {
    let (a, _b) = par(VarianteCert::Completo, VarianteCert::Completo);
    let e = a.enviar_mensagem("alguem@sumido.test", "oi").unwrap_err();
    assert_eq!(e.condicao(), Some("remote-server-not-found"), "erro: {e}");
}

#[test]
fn tls_direto_tambem_faz_external() {
    let (a, b) = par(VarianteCert::Completo, VarianteCert::Completo);
    let s = a
        .conectar_em("127.0.0.1", b.porta_direta(), "beta.test")
        .expect("direct tls conecta");
    assert_eq!(s.caminho(), CaminhoAutenticacao::Externo);
    s.enviar_mensagem("maria@beta.test", "pelo 5270")
        .expect("envia");
    b.esperar_mensagem_de("alfa.test", "pelo 5270")
        .expect("recebe");
}

#[test]
fn segredo_de_dialback_nao_aparece_em_erro_nem_em_stanza() {
    // O segredo é da instalação: erro nenhum o carrega.
    let rede = Rede::nova();
    let mut ca = cfg("alfa.test", VarianteCert::Completo);
    ca.oferecer_external = false;
    let a = Peer::subir(ca, rede.clone()).expect("alfa");
    let e = a.enviar_mensagem("x@sumido.test", "oi").unwrap_err();
    assert!(
        !format!("{e}").contains("segredo-da-instalacao"),
        "erro vazou segredo: {e}"
    );
    let _ = Arc::clone(&rede);
}

// — Testes de discriminação (fase 7) —

fn cfg_curto(dominio: &str, variante: VarianteCert) -> ConfigPeer {
    let mut c = cfg(dominio, variante);
    c.timeout = Duration::from_secs(2);
    c
}

#[test]
fn dialback_mesmo_quando_o_outro_oferece_external() {
    // Quem não oferece EXTERNAL não pode ser arrastado pra
    // ele só porque o outro lado o anuncia: o caminho é
    // dialback, registrado como dialback.
    let rede = Rede::nova();
    let mut ca = cfg("alfa.test", VarianteCert::Completo);
    ca.oferecer_external = false;
    let a = Peer::subir(ca, rede.clone()).expect("alfa");
    let b = Peer::subir(cfg("beta.test", VarianteCert::Completo), rede).expect("beta");
    let s = a.conectar("beta.test").expect("conecta por dialback");
    assert_eq!(s.caminho(), CaminhoAutenticacao::Dialback);
    assert_eq!(
        b.caminho_com("alfa.test"),
        Some(CaminhoAutenticacao::Dialback)
    );
}

#[test]
fn esperas_do_peer_recusam_meio_caso() {
    let rede = Rede::nova();
    let a =
        Peer::subir(cfg_curto("alfa.test", VarianteCert::Completo), rede.clone()).expect("alfa");
    let b = Peer::subir(cfg_curto("beta.test", VarianteCert::Completo), rede).expect("beta");
    let s = a.conectar("beta.test").expect("conecta");
    s.enviar_mensagem("maria@beta.test", "trecho errado")
        .unwrap();
    s.enviar_presenca().unwrap();
    std::thread::sleep(Duration::from_millis(300));
    // Remetente certo, trecho errado: não casa.
    let e = b
        .esperar_mensagem_de("alfa.test", "trecho certo")
        .unwrap_err();
    assert_eq!(e.codigo(), "ERR_S2S_TIMEOUT", "erro: {e}");
    // Trecho certo, remetente errado: não casa.
    let e = b
        .esperar_mensagem_de("beta.test", "trecho errado")
        .unwrap_err();
    assert_eq!(e.codigo(), "ERR_S2S_TIMEOUT", "erro: {e}");
    // Presença de outro domínio: não casa.
    let e = b.esperar_presenca_de("gama.test").unwrap_err();
    assert_eq!(e.codigo(), "ERR_S2S_TIMEOUT", "erro: {e}");
    // E as esperas certas funcionam.
    b.esperar_mensagem_de("alfa.test", "trecho errado")
        .expect("a certa casa");
    b.esperar_presenca_de("alfa.test").expect("presença casa");
}

#[test]
fn mensagem_para_dominio_nao_servido_volta_host_unknown() {
    let (a, b) = par(VarianteCert::Completo, VarianteCert::Completo);
    let s = a.conectar("beta.test").expect("conecta");
    // Endereçada a um terceiro domínio pela fronteira com
    // beta: o beta responde o erro nomeado na mesma sessão.
    s.enviar_mensagem("maria@fantasma.test", "oi")
        .expect("envia");
    // O erro volta com from/to trocados, como manda o
    // protocolo: quem assina é o endereço fantasma.
    let erro = a
        .esperar_mensagem_de("fantasma.test", "host-unknown")
        .expect("o erro volta");
    assert!(erro.contains("type='error'"), "erro: {erro}");
    let _ = b;
}

#[test]
fn erro_do_peer_se_descreve_e_sessao_se_descreve() {
    let (a, _b) = par(VarianteCert::Completo, VarianteCert::Completo);
    let e = a.enviar_mensagem("x@sumido.test", "oi").unwrap_err();
    assert_eq!(e.passo(), "S5");
    assert_eq!(e.codigo(), "ERR_S2S_ROTA");
    assert!(
        e.evidencia().contains("sumido.test"),
        "evidência: {}",
        e.evidencia()
    );
    let texto = format!("{e}");
    assert!(texto.contains("ERR_S2S_ROTA"), "{texto}");
    let s = a.conectar("beta.test").expect("conecta");
    let dbg = format!("{s:?}");
    assert!(dbg.contains("beta.test"), "{dbg}");
    assert!(dbg.contains("Externo"), "{dbg}");
}
