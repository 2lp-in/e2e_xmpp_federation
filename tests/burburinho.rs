//! Aceite do ticket #9: a suíte de contrato contra o
//! driver do Burburinho, a rodada c2s com o agente
//! validador e a rodada s2s com o peer roteirizado —
//! tudo contra um Burburinho descartável, construído do
//! commit registrado e configurado do zero pela bancada.

use e2e_xmpp_federation::agente::{Agente, ConfigConexao};
use e2e_xmpp_federation::burburinho::BurburinhoDriver;
use e2e_xmpp_federation::contrato::executar_suite;
use e2e_xmpp_federation::driver::{Capacidades, CenarioCertificado, Driver, Pedido};
use e2e_xmpp_federation::peer::{CaminhoAutenticacao, ConfigPeer, Peer, Rede, VarianteCert};
use std::sync::{Arc, Mutex};
use std::time::Duration;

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
    }
}

fn pedido() -> Pedido {
    Pedido {
        dominio: "alfa.test".to_string(),
        cenario: CenarioCertificado::CaBancada,
        capacidades: capacidades(),
    }
}

fn cfg_agente(d: &BurburinhoDriver, usuario: &str, recurso: &str, sm: bool) -> ConfigConexao {
    cfg_agente_prazo(d, usuario, recurso, sm, 10)
}

fn cfg_agente_prazo(
    d: &BurburinhoDriver,
    usuario: &str,
    recurso: &str,
    sm: bool,
    segundos: u64,
) -> ConfigConexao {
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
        timeout: Duration::from_secs(segundos),
    }
}

/// O passo C1 medido com as tentativas à mostra: a
/// subida STARTTLS da 5222 do Burburinho tem a corrida
/// do burburinho#65 (o handshake herda o teto de leitura
/// de 100 ms da fase em claro e morre com EAGAIN sob
/// carga — 1 em 8 logins medidos na execução do #9). A
/// rodada tenta de novo quando a falha é ESSA, e só
/// essa, e devolve o número de tentativas pro placar
/// registrar sem maquiagem; qualquer outra falha é dura.
fn conectar_registrando(
    d: &BurburinhoDriver,
    usuario: &str,
    recurso: &str,
    sm: bool,
    segundos: u64,
) -> (Agente, u32) {
    let mut tentativas = 0;
    loop {
        tentativas += 1;
        match Agente::conectar_starttls(&cfg_agente_prazo(d, usuario, recurso, sm, segundos)) {
            Ok(a) => return (a, tentativas),
            Err(e) if tentativas < 5 && format!("{e}").contains("handshake TLS falhou") => {
                continue;
            }
            Err(e) => panic!("conectar {usuario}/{recurso} (tentativa {tentativas}): {e}"),
        }
    }
}

/// A retomada SM pela mesma régua da conexão: a falha
/// de handshake acontece antes de qualquer stanza de
/// retomada trocar de mãos, então a sessão hibernada
/// não é consumida pela tentativa morta.
fn retomar_registrando(
    d: &BurburinhoDriver,
    usuario: &str,
    recurso: &str,
    previd: &str,
    h: u64,
) -> (Agente, u32) {
    let mut tentativas = 0;
    loop {
        tentativas += 1;
        match Agente::retomar(&cfg_agente(d, usuario, recurso, true), previd, h) {
            Ok(a) => return (a, tentativas),
            Err(e) if tentativas < 5 && format!("{e}").contains("handshake TLS falhou") => {
                continue;
            }
            Err(e) => panic!("retomar {usuario}/{recurso} (tentativa {tentativas}): {e}"),
        }
    }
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
    let mut d = BurburinhoDriver::novo();
    d.provisionar(&pedido()).expect("provisionar");
    d.criar_conta("alice", "senha-de-bancada").expect("alice");
    d.criar_conta("bob", "senha-de-bancada").expect("bob");
    d.criar_conta("carol", "senha-de-bancada").expect("carol");

    // C1 + C3: as duas pontas sobem, roster mútuo, presença
    // e mensagem com os dois online.
    let (mut alice, c1_alice) = conectar_registrando(&d, "alice", "celular", false, 10);
    let (mut bob, c1_bob) = conectar_registrando(&d, "bob", "celular", false, 10);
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
    alice.anunciar_presenca().expect("presenca pos-roster");
    bob.esperar_presenca("alice@alfa.test", None)
        .expect("bob ve alice");

    // C3, segunda metade: presença não vaza pra quem não
    // assina. A carol, sem assinatura nenhuma com a alice,
    // espera no prazo curto e não recebe nada.
    let (mut carol, _) = conectar_registrando(&d, "carol", "celular", false, 3);
    carol.anunciar_presenca().expect("presenca carol");
    alice.anunciar_presenca().expect("presenca pra assinante");
    assert!(
        carol.esperar_presenca("alice@alfa.test", None).is_err(),
        "presenca da alice vazou pra carol, que nao assina"
    );
    carol.sair().expect("carol sai");

    // C4: mensagem ida e volta, ao vivo.
    alice
        .enviar_mensagem("bob@alfa.test", "rodada burburinho um")
        .expect("envia");
    bob.esperar_mensagem("alice@alfa.test", "rodada burburinho um")
        .expect("bob recebe");
    bob.enviar_mensagem("alice@alfa.test", "resposta da rodada um")
        .expect("bob responde");
    alice
        .esperar_mensagem("bob@alfa.test", "resposta da rodada um")
        .expect("alice recebe a volta");

    // C5: offline — bob sai, alice manda, bob volta e
    // recebe da fila.
    bob.sair().expect("bob sai");
    // O servidor precisa processar o logout: mensagem
    // enviada com a sessão ainda morrendo não cai na
    // caixa offline (corrida real, provada no #6).
    std::thread::sleep(Duration::from_millis(500));
    alice
        .enviar_mensagem("bob@alfa.test", "guardada no burburinho")
        .expect("envia offline");
    let (mut bob, _) = conectar_registrando(&d, "bob", "celular", false, 10);
    bob.anunciar_presenca().expect("presenca volta");
    bob.esperar_mensagem("alice@alfa.test", "guardada no burburinho")
        .expect("bob recebe offline");

    // C6: MAM — o arquivo da conversa responde com a
    // mensagem.
    let arq = bob
        .consultar_arquivo("alice@alfa.test")
        .expect("mam responde");
    assert!(arq.contagem >= 1, "mam vazio: {arq:?}");
    assert!(
        arq.resultados
            .iter()
            .any(|r| r.contains("rodada burburinho um")),
        "mam sem a mensagem: {:?}",
        arq.resultados
    );

    // C7: carbons — a cópia da que sai chega ao segundo
    // recurso; a da que chega, não: é a divergência
    // nomeada do burburinho#68, com guarda logo abaixo.
    let (mut alice2, _) = conectar_registrando(&d, "alice", "tablet", false, 10);
    alice2.ligar_carbons().expect("carbons on");
    // Prioridade menor que a do celular: os servidores só
    // carbon-copiam pros recursos fora da prioridade
    // máxima (achado do #6).
    alice2
        .anunciar_presenca_prioridade(-1)
        .expect("presenca tablet");
    bob.enviar_mensagem("alice@alfa.test", "copia pra familia")
        .expect("bob envia");
    // Divergência nomeada com guarda — burburinho#68: no
    // caminho de JID bare, o Burburinho entrega o
    // ORIGINAL a todas as sessões ao vivo, inclusive a de
    // prioridade −1, e não gera a cópia `received`
    // (desenho documentado em docs/carbons.md dele,
    // divergindo da RFC 6121 §8.5.2.1.1 e da coreografia
    // C7 da SPEC-001). A guarda quebra nos dois sentidos:
    // se o tablet parar de receber o original, ou passar
    // a receber o `received`, este passo reprova até a
    // guarda sair e o C7 voltar à forma da SPEC.
    alice2
        .esperar_mensagem("bob@alfa.test", "copia pra familia")
        .expect("guarda do burburinho#68: o tablet devia receber o ORIGINAL da mensagem de bare");
    assert!(
        alice2.esperar_carbon("copia pra familia").is_err(),
        "guarda do burburinho#68: o tablet recebeu a cópia received — a divergência mudou, revisar o C7"
    );
    println!(
        "divergência nomeada: C7-chegada pelo burburinho#68 (original entregue ao recurso de prioridade −1, sem cópia received)"
    );
    alice
        .enviar_mensagem("bob@alfa.test", "saindo com copia")
        .expect("alice envia");
    alice2
        .esperar_carbon("saindo com copia")
        .expect("carbon de saida");

    // C8: SM — duas mensagens, a primeira confirmada, a
    // segunda não; queda sem adeus e retomada reenviando
    // só a não confirmada (a régua da SPEC-001).
    let (mut sm, _) = conectar_registrando(&d, "alice", "sm", true, 10);
    let previd = sm.previd().expect("previd").to_string();
    bob.enviar_mensagem("alice@alfa.test/sm", "primeira da queda")
        .expect("bob envia 1");
    sm.esperar_mensagem("bob@alfa.test", "primeira da queda")
        .expect("alice recebe a primeira");
    bob.enviar_mensagem("alice@alfa.test/sm", "segunda da queda")
        .expect("bob envia 2");
    // A cliente recebe a segunda de verdade antes de
    // confirmar só a primeira: sem a leitura, o ack e a
    // queda correm com a entrega dentro do servidor e a
    // stanza se perde na desmontagem da sessão (corrida
    // medida na execução do #9 — com a entrega assentada,
    // o reenvio do Burburinho é o certo, provado por
    // sonda). A coreografia é esta: recebeu as duas,
    // confirmou uma.
    sm.esperar_mensagem("bob@alfa.test", "segunda da queda")
        .expect("alice recebe a segunda");
    sm.confirmar_ate(1).expect("confirma so a primeira");
    sm.derrubar_sem_adeus();
    // O servidor precisa notar a queda pra hibernar a
    // sessão: retomar antes disso é item-not-found de
    // verdade (corrida real, provada no #6).
    std::thread::sleep(Duration::from_millis(600));
    let (retomada, c8_tentativas) = retomar_registrando(&d, "alice", "sm", &previd, 1);
    let reenviadas = retomada.stanzas_reenviadas();
    assert!(
        reenviadas.iter().any(|s| s.contains("segunda da queda")),
        "a nao confirmada devia voltar: {reenviadas:?}"
    );
    assert!(
        !reenviadas.iter().any(|s| s.contains("primeira da queda")),
        "a confirmada nao devia voltar: {reenviadas:?}"
    );

    // C2: TLS direto na porta de Direct TLS dele.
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
    // O placar do C1, sem maquiagem: quantas tentativas
    // cada login STARTTLS levou nesta rodada (a corrida
    // do burburinho#65 aparece aqui quando aparece).
    println!(
        "C1 STARTTLS: alice={c1_alice} tentativa(s), bob={c1_bob} tentativa(s); retomada SM={c8_tentativas} tentativa(s)"
    );
    let prova = d.desmontar().expect("desmontar");
    assert!(prova.completa(), "prova incompleta: {prova:?}");
}

fn cfg_peer(dominio: &str, variante: VarianteCert, oferecer_external: bool) -> ConfigPeer {
    ConfigPeer {
        dominio: dominio.to_string(),
        dominios: vec![dominio.to_string()],
        segredo_dialback: format!("segredo-da-instalacao-{dominio}"),
        variante,
        segura: false,
        oferecer_external,
        registrar_na_rede: true,
        timeout: Duration::from_secs(8),
    }
}

#[test]
fn rodada_s2s_com_o_peer() {
    let _trava = travar();
    let rede: Arc<Rede> = Rede::nova();
    let mut d = BurburinhoDriver::da_rede(&rede);
    d.provisionar(&pedido()).expect("provisionar");
    d.criar_conta("alice", "senha-de-bancada").expect("alice");
    let end = d.enderecos().expect("enderecos");
    let porta_s2s = end.s2s_starttls.expect("s2s starttls");
    // O peer aprende onde o servidor real mora: é por este
    // registro que a verificação de dialback volta nele.
    rede.registrar_servidor(
        "alfa.test",
        porta_s2s,
        end.s2s_direct_tls.expect("s2s direta"),
    );

    // — S2, ida: o peer de certificado completo federa por
    // EXTERNAL com o Burburinho e a mensagem chega na
    // conta local.
    let beta = Peer::subir(
        cfg_peer("beta.test", VarianteCert::Completo, true),
        rede.clone(),
    )
    .expect("peer beta sobe");
    d.registrar_srv(
        "beta.test",
        "beta.test",
        beta.porta_starttls(),
        beta.porta_direta(),
    );
    let sessao = beta
        .conectar_em("127.0.0.1", porta_s2s, "alfa.test")
        .expect("conecta no burburinho");
    assert_eq!(
        sessao.caminho(),
        CaminhoAutenticacao::Externo,
        "a federacao com o burburinho devia ser EXTERNAL"
    );
    sessao
        .enviar_mensagem("alice@alfa.test", "federacao real no burburinho")
        .expect("envia");

    let (mut alice, _) = conectar_registrando(&d, "alice", "celular", false, 10);
    alice.anunciar_presenca().expect("presenca");
    alice
        .esperar_mensagem("bancada@beta.test", "federacao real no burburinho")
        .expect("alice recebe da federacao");

    // — S1: o disco do Burburinho lido pela via s2s.
    let disco = sessao
        .consultar_disco("alfa.test", "info")
        .expect("disco pela via s2s");
    assert!(
        disco.contains("identity") || disco.contains("<feature"),
        "disco sem identidade nem capacidades: {disco}"
    );

    // — S2, volta: a alice manda pra conta do peer e o
    // Burburinho abre a via sozinho (SRV da bancada,
    // EXTERNAL de novo, caminho registrado no peer).
    alice
        .enviar_mensagem("carol@beta.test", "resposta pela fronteira")
        .expect("alice envia pra fora");
    beta.esperar_mensagem_de("alfa.test", "resposta pela fronteira")
        .expect("peer recebe a volta");
    assert_eq!(
        beta.caminho_com("alfa.test"),
        Some(CaminhoAutenticacao::Externo),
        "a volta devia ter autenticado por EXTERNAL"
    );

    // — S4: o par de certificado estilo Let's Encrypt
    // (só serverAuth) federa por EXTERNAL — a regressão
    // do burburinho#50, medida no servidor de hoje.
    let gama = Peer::subir(
        cfg_peer("gama.test", VarianteCert::EstiloLetsEncrypt, true),
        rede.clone(),
    )
    .expect("peer gama sobe");
    d.registrar_srv(
        "gama.test",
        "gama.test",
        gama.porta_starttls(),
        gama.porta_direta(),
    );
    let sessao_gama = gama
        .conectar_em("127.0.0.1", porta_s2s, "alfa.test")
        .expect("gama conecta");
    assert_eq!(
        sessao_gama.caminho(),
        CaminhoAutenticacao::Externo,
        "certificado estilo Let's Encrypt devia federar por EXTERNAL"
    );
    sessao_gama
        .enviar_mensagem("alice@alfa.test", "let's encrypt no burburinho")
        .expect("gama envia");
    alice
        .esperar_mensagem("bancada@gama.test", "let's encrypt no burburinho")
        .expect("alice recebe do gama");

    // — S6: o par sem certificado confiável, sem oferecer
    // EXTERNAL: a reserva é o dialback, com a verificação
    // voltando no autoritativo (o peer) pela tabela SRV.
    let delta = Peer::subir(
        cfg_peer("delta.test", VarianteCert::NaoConfiavel, false),
        rede.clone(),
    )
    .expect("peer delta sobe");
    d.registrar_srv(
        "delta.test",
        "delta.test",
        delta.porta_starttls(),
        delta.porta_direta(),
    );
    let sessao_delta = delta
        .conectar_em("127.0.0.1", porta_s2s, "alfa.test")
        .expect("delta conecta");
    assert_eq!(
        sessao_delta.caminho(),
        CaminhoAutenticacao::Dialback,
        "sem certificado confiavel, o caminho devia ser dialback"
    );
    sessao_delta
        .enviar_mensagem("alice@alfa.test", "dialback no burburinho")
        .expect("delta envia");
    alice
        .esperar_mensagem("bancada@delta.test", "dialback no burburinho")
        .expect("alice recebe do delta");

    alice.sair().expect("alice sai");
    drop(beta);
    drop(gama);
    drop(delta);
    let prova = d.desmontar().expect("desmontar");
    assert!(prova.completa(), "prova incompleta: {prova:?}");
}
