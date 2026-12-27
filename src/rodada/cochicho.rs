//! As trilhas do Cochicho como cliente sob teste
//! (ticket #12): a coreografia c2s com o ator sendo o
//! transporte do próprio Cochicho contra servidores
//! descartáveis. O desenho e o estado de estreia de
//! cada linha moram em `docs/cochicho.md`.

use super::{Celula, Resultado, Roteiro, TrilhaResultado, Via};
use crate::agente::{Agente, ConfigConexao, ErroAgente};
use crate::cochicho::{Artefato, EventoPonta, RetomadaSm, SessaoCochicho, preparar_artefato};
use crate::driver::{Capacidades, CenarioCertificado, Driver, LinhaLog, Pedido, ProvaDesmontagem};
use crate::prosody::ProsodyDriver;
use std::time::Duration;

const SENHA: &str = "senha-de-bancada";
const DOMINIO: &str = "alfa.test";
const PRAZO: Duration = Duration::from_secs(15);

fn pedido_ws() -> Pedido {
    Pedido {
        dominio: DOMINIO.to_string(),
        cenario: CenarioCertificado::CaBancada,
        capacidades: Capacidades {
            mam: true,
            carbons: true,
            stream_management: true,
            dialback: false,
            websocket: true,
            // Direct TLS não é declarado: a trilha não
            // o mede (o C2 é o não-suporte declarado do
            // cliente) e a bancada do Prosody não tem
            // s2s em TLS direto — declarar faria o
            // contrato cobrar um endereço que o driver
            // não fornece (a régua de tests/prosody.rs).
            direct_tls: false,
            // PEP declarado (ticket #57): a família
            // OMEMO publica e lê nós PEP; sem a
            // capacidade o Prosody da bancada não liga
            // o mod_pep e o publish é service-unavailable.
            pep: true,
        },
    }
}

fn cfg_agente(porta: u16, ca_der: Vec<u8>, usuario: &str, recurso: &str) -> ConfigConexao {
    ConfigConexao {
        host: "127.0.0.1".to_string(),
        porta,
        dominio: DOMINIO.to_string(),
        usuario: usuario.to_string(),
        senha: SENHA.to_string(),
        recurso: recurso.to_string(),
        ca_der,
        sm: false,
        timeout: Duration::from_secs(10),
    }
}

fn erro_agente(e: ErroAgente) -> String {
    format!("{e:?}")
}

/// A stanza tem o tipo pedido, qualquer que seja o
/// estilo de aspa da serialização.
fn contem_tipo(xml: &str, tipo: &str) -> bool {
    xml.contains(&format!("type='{tipo}'")) || xml.contains(&format!("type=\"{tipo}\""))
}

fn eh_resultado(xml: &str, id: &str) -> bool {
    xml.contains("<iq") && xml.contains(id) && contem_tipo(xml, "result")
}

struct Estado {
    d: ProsodyDriver,
    artefato: Artefato,
    endpoint: String,
    ca_der: Vec<u8>,
    alice: Option<SessaoCochicho>,
    alice2: Option<SessaoCochicho>,
    bob: Option<Agente>,
    bob_ponta: Option<SessaoCochicho>,
    alice_device: Option<u32>,
    bob_device: Option<u32>,
    pontas_ausentes: bool,
}

impl Estado {
    fn conectar(&self, usuario: &str, recurso: &str) -> Result<SessaoCochicho, String> {
        SessaoCochicho::conectar(
            &self.artefato,
            &format!("{usuario}@{DOMINIO}"),
            SENHA,
            &self.endpoint,
            recurso,
            &self.ca_der,
        )
    }

    fn cfg_bob(&self) -> ConfigConexao {
        let e = self.d.enderecos().expect("enderecos");
        cfg_agente(
            e.c2s_starttls.expect("porta c2s"),
            self.d.ca_der(),
            "bob",
            "celular",
        )
    }

    /// Encerra uma sessão da ponta e acumula o fato da
    /// morte do processo na prova da trilha.
    fn encerrar_sessao(&mut self, s: Option<SessaoCochicho>) {
        if let Some(s) = s {
            let ausente = s.encerrar();
            self.pontas_ausentes = self.pontas_ausentes && ausente;
        }
    }
}

/// O encerramento comum: fecha as sessões, encerra as
/// pontas, desmonta o servidor e devolve a trilha —
/// prova de desmontagem incompleta vira célula de
/// falha própria, como nas outras trilhas.
fn encerrar(mut r: Roteiro<Estado>, nome: &str, sut: String) -> TrilhaResultado {
    if let Some(a) = r.estado.alice.as_mut() {
        a.fechar();
    }
    if let Some(a) = r.estado.alice2.as_mut() {
        a.fechar();
    }
    if let Some(b) = r.estado.bob_ponta.as_mut() {
        b.fechar();
    }
    let alice = r.estado.alice.take();
    let alice2 = r.estado.alice2.take();
    let bob_ponta = r.estado.bob_ponta.take();
    r.estado.encerrar_sessao(alice);
    r.estado.encerrar_sessao(alice2);
    r.estado.encerrar_sessao(bob_ponta);
    if let Some(b) = r.estado.bob.as_mut() {
        let _ = b.sair();
    }
    let logs: Vec<LinhaLog> = r.estado.d.coletar_logs().unwrap_or_default();
    let prova = r.estado.d.desmontar();
    let (desmontagem, falha) = montar_prova(&prova, r.estado.pontas_ausentes);
    if let Some(f) = falha {
        r.celulas.push(Celula::falha("desmontar", Via::Contrato, f));
    }
    TrilhaResultado {
        nome: nome.to_string(),
        sut,
        celulas: r.celulas,
        logs,
        disco: None,
        desmontagem,
    }
}

fn montar_prova(
    prova: &Result<ProvaDesmontagem, crate::driver::ErroDriver>,
    pontas_ausentes: bool,
) -> (Option<String>, Option<String>) {
    match prova {
        Ok(p) => {
            let texto = Some(format!(
                "prosody: {p:?}; pontas ausentes: {pontas_ausentes}"
            ));
            let falha = if p.completa() && pontas_ausentes {
                None
            } else {
                Some(format!(
                    "prova de desmontagem incompleta: prosody {p:?}, pontas ausentes {pontas_ausentes}"
                ))
            };
            (texto, falha)
        }
        Err(e) => (None, Some(format!("desmontar o prosody falhou: {e:?}"))),
    }
}

/// A trilha medida: Cochicho × Prosody descartável
/// com WebSocket, estágio R.
pub fn prosody() -> TrilhaResultado {
    let preparo = preparar_artefato();
    let mut d = ProsodyDriver::novo();
    let setup = preparo.as_ref().map_err(|e| e.clone()).and_then(|_| {
        d.provisionar(&pedido_ws())
            .map_err(|e| format!("{e:?}"))
            .and_then(|_| d.criar_conta("alice", SENHA).map_err(|e| format!("{e:?}")))
            .and_then(|_| d.criar_conta("bob", SENHA).map_err(|e| format!("{e:?}")))
    });
    let artefato = match preparo {
        Ok(a) => a,
        Err(e) => {
            // Sem artefato não há nem servidor pra
            // desmontar com sentido: a trilha nasce com
            // a falha do preparo no C1 e o resto não
            // executado, e o pacote registra a causa.
            let mut r = Roteiro::novo(());
            r.passo("C1", Via::C2s, move |_| {
                Err(format!("preparo do artefato: {e}"))
            });
            for f in [
                "C3", "C4", "C5", "C6", "C7", "C8", "C2", "OM1", "OM2", "OM3",
            ] {
                r.passo(f, Via::C2s, |_| Ok(String::new()));
            }
            return TrilhaResultado {
                nome: "c2s:cochicho×prosody".to_string(),
                sut: "Cochicho (artefato não preparado)".to_string(),
                celulas: r.celulas,
                logs: Vec::new(),
                disco: None,
                desmontagem: None,
            };
        }
    };
    let commit = artefato.commit.clone();
    let sut = format!(
        "Cochicho (cochicho-core do Lauda, commit {}) × Prosody 0.12.4-1build3 (pinado)",
        &commit[..12]
    );
    let endpoint = d
        .enderecos()
        .ok()
        .and_then(|e| e.c2s_websocket)
        .map(|p| format!("wss://{DOMINIO}:{p}/xmpp-websocket"))
        .unwrap_or_default();
    let ca_der = d.ca_der();
    let mut r = Roteiro::novo(Estado {
        d,
        artefato,
        endpoint,
        ca_der,
        alice: None,
        alice2: None,
        bob: None,
        bob_ponta: None,
        alice_device: None,
        bob_device: None,
        pontas_ausentes: true,
    });
    if let Err(e) = setup {
        r.passo("C1", Via::C2s, move |_| Err(format!("setup: {e}")));
        for f in [
            "C3", "C4", "C5", "C6", "C7", "C8", "C2", "OM1", "OM2", "OM3",
        ] {
            r.passo(f, Via::C2s, |_| Ok(String::new()));
        }
        return encerrar(r, "c2s:cochicho×prosody", sut);
    }

    // C1 — o login na variante WebSocket: framing,
    // SCRAM-SHA-256 e bind pelo transporte do
    // Cochicho; a contraparte (bob) entra pelo agente.
    r.passo("C1", Via::C2s, |e| {
        let alice = e.conectar("alice", "celular")?;
        let jid = alice.jid_completo.clone();
        let mut bob = Agente::conectar_starttls(&e.cfg_bob()).map_err(erro_agente)?;
        // Como nas trilhas do agente: sem presença
        // inicial o recurso não é disponível e o
        // servidor não entrega presença nem mensagem
        // pro JID bare (RFC 6121) — o C3 morria no
        // prazo por isso, com o subscribe da alice
        // sem destino.
        bob.anunciar_presenca().map_err(erro_agente)?;
        e.alice = Some(alice);
        e.bob = Some(bob);
        Ok(format!(
            "login WebSocket (RFC 7395) pelo transporte do Cochicho: SCRAM-SHA-256 + bind, jid {jid}; TLS do wss contra a CA da bancada"
        ))
    });

    // C2 — declarado: o núcleo só tem transporte
    // WebSocket; Direct TLS em socket cru não é
    // capacidade deste cliente.
    r.passo_com_resultado("C2", Via::C2s, |_| {
        Ok((
            Resultado::NaoSuportado(
                "o cochicho-core só tem transporte WebSocket (spec de desenho do Lauda, §5; lib.rs do núcleo): login por Direct TLS em socket cru não é capacidade deste cliente".to_string(),
            ),
            "declaração do próprio SUT, conferida na árvore do commit pinado".to_string(),
        ))
    });

    // C3 — roster e presença, com as stanzas da alice
    // compostas através da porta de transporte.
    r.passo("C3", Via::C2s, |e| {
        let alice = e.alice.as_mut().unwrap();
        alice.enviar("<presence xmlns='jabber:client'/>")?;
        alice.enviar(
            "<iq xmlns='jabber:client' type='set' id='roster-cochicho-1'><query xmlns='jabber:iq:roster'><item jid='bob@alfa.test'/></query></iq>",
        )?;
        alice.esperar_stanza(|x| eh_resultado(x, "roster-cochicho-1"), PRAZO)?;
        alice.enviar(
            "<presence xmlns='jabber:client' to='bob@alfa.test' type='subscribe'/>",
        )?;
        let bob = e.bob.as_mut().unwrap();
        bob.esperar_assinatura_de("alice@alfa.test")
            .map_err(erro_agente)?;
        bob.aprovar_assinatura("alice@alfa.test")
            .map_err(erro_agente)?;
        let alice = e.alice.as_mut().unwrap();
        // A régua é a das trilhas do agente: o Prosody
        // NÃO retransmite o <presence type='subscribed'/>
        // do aprovador pra quem pediu — ele processa a
        // mudança de estado e o efeito visível é o
        // subscribe de volta do bob (e a presença dele).
        // Esperar o subscribed literal travava o passo
        // no prazo com a stanza certa já entregue
        // (provado no fio, diagnóstico do C3).
        alice.esperar_stanza(|x| contem_tipo(x, "subscribe"), PRAZO)?;
        alice.enviar(
            "<presence xmlns='jabber:client' to='bob@alfa.test' type='subscribed'/>",
        )?;
        alice.enviar("<presence xmlns='jabber:client'/>")?;
        e.bob
            .as_mut()
            .unwrap()
            .esperar_presenca("alice@alfa.test", None)
            .map_err(erro_agente)?;
        Ok("roster mútuo em both pelo transporte do Cochicho; presença entregue ao assinante".to_string())
    });

    // C4 — mensagem ida e volta.
    r.passo("C4", Via::C2s, |e| {
        let alice = e.alice.as_mut().unwrap();
        alice.enviar(
            "<message xmlns='jabber:client' to='bob@alfa.test' type='chat'><body>rodada cochicho um</body></message>",
        )?;
        let bob = e.bob.as_mut().unwrap();
        bob.esperar_mensagem("alice@alfa.test", "rodada cochicho um")
            .map_err(erro_agente)?;
        bob.enviar_mensagem("alice@alfa.test", "resposta da rodada cochicho")
            .map_err(erro_agente)?;
        e.alice
            .as_mut()
            .unwrap()
            .esperar_stanza(|x| x.contains("resposta da rodada cochicho"), PRAZO)?;
        Ok("mensagem ao vivo nos dois sentidos, a da alice pelo transporte do Cochicho".to_string())
    });

    // C5 — offline: o bob sai, a alice manda, o bob
    // recebe da fila ao voltar.
    r.passo("C5", Via::C2s, |e| {
        e.bob.take().unwrap().sair().map_err(erro_agente)?;
        std::thread::sleep(Duration::from_millis(500));
        let alice = e.alice.as_mut().unwrap();
        alice.enviar(
            "<message xmlns='jabber:client' to='bob@alfa.test' type='chat'><body>guardada pro cochicho</body></message>",
        )?;
        let mut bob = Agente::conectar_starttls(&e.cfg_bob()).map_err(erro_agente)?;
        bob.anunciar_presenca().map_err(erro_agente)?;
        bob.esperar_mensagem("alice@alfa.test", "guardada pro cochicho")
            .map_err(erro_agente)?;
        e.bob = Some(bob);
        Ok("bob saiu, recebeu da fila offline ao voltar; a remetente é o Cochicho".to_string())
    });

    // C6 — MAM: a alice consulta o arquivo da conversa
    // com o bob pelo próprio transporte.
    r.passo("C6", Via::C2s, |e| {
        let alice = e.alice.as_mut().unwrap();
        alice.enviar(
            "<iq xmlns='jabber:client' type='set' id='mam-cochicho-1'><query xmlns='urn:xmpp:mam:2'><x xmlns='jabber:x:data' type='submit'><field var='FORM_TYPE' type='hidden'><value>urn:xmpp:mam:2</value></field><field var='with'><value>bob@alfa.test</value></field></x></query></iq>",
        )?;
        let limite = std::time::Instant::now() + Duration::from_secs(20);
        let mut resultados = Vec::new();
        loop {
            let restante = limite.saturating_duration_since(std::time::Instant::now());
            if restante.is_zero() {
                return Err("MAM sem <fin> no prazo".to_string());
            }
            match alice.proximo(restante)? {
                EventoPonta::Stanza(xml) => {
                    if xml.contains("mam-cochicho-1") && xml.contains("<fin") {
                        break;
                    }
                    if xml.contains("<result") && xml.contains("urn:xmpp:mam:2") {
                        resultados.push(xml);
                    }
                }
                EventoPonta::Caiu(erro) => return Err(format!("o fio caiu no MAM: {erro}")),
                EventoPonta::Esgotado => return Err("MAM sem <fin> no prazo".to_string()),
                _ => {}
            }
        }
        if resultados.iter().any(|x| x.contains("rodada cochicho um")) {
            Ok(format!(
                "MAM responde com a conversa ({} resultados)",
                resultados.len()
            ))
        } else {
            Err(format!("MAM sem a mensagem de C4: {resultados:?}"))
        }
    });

    // C7 — carbons: o segundo recurso da alice é outra
    // sessão do Cochicho (o tablet), com prioridade −1.
    r.passo("C7", Via::C2s, |e| {
        let mut alice2 = e.conectar("alice", "tablet")?;
        alice2.enviar(
            "<iq xmlns='jabber:client' type='set' id='carbons-cochicho-1'><enable xmlns='urn:xmpp:carbons:2'/></iq>",
        )?;
        alice2.esperar_stanza(|x| eh_resultado(x, "carbons-cochicho-1"), PRAZO)?;
        alice2.enviar("<presence xmlns='jabber:client'><priority>-1</priority></presence>")?;
        // Barreira na própria sessão do tablet (a régua
        // do #37): a resposta do iq prova que a
        // presença de prioridade −1 pousou antes de o
        // bob mandar.
        alice2.enviar(
            "<iq xmlns='jabber:client' type='get' id='barreira-cochicho-1' to='alfa.test'><query xmlns='http://jabber.org/protocol/disco#info'/></iq>",
        )?;
        alice2.esperar_stanza(|x| eh_resultado(x, "barreira-cochicho-1"), PRAZO)?;
        e.bob
            .as_mut()
            .unwrap()
            .enviar_mensagem("alice@alfa.test", "copia pra familia")
            .map_err(erro_agente)?;
        e.alice
            .as_mut()
            .unwrap()
            .esperar_stanza(|x| x.contains("copia pra familia"), PRAZO)?;
        let chegada = alice2.esperar_stanza(|x| x.contains("copia pra familia"), PRAZO)?;
        if !(chegada.contains("<received") && chegada.contains("urn:xmpp:carbons:2")) {
            return Err(format!(
                "o tablet recebeu a entrega na forma errada (esperado o carbon received): {chegada}"
            ));
        }
        e.alice.as_mut().unwrap().enviar(
            "<message xmlns='jabber:client' to='bob@alfa.test' type='chat'><body>saindo com copia</body></message>",
        )?;
        alice2.esperar_stanza(
            |x| x.contains("saindo com copia") && x.contains("<sent"),
            PRAZO,
        )?;
        e.alice2 = Some(alice2);
        Ok("cópia received no tablet e cópia sent conferidas, as duas sessões são Cochicho".to_string())
    });

    // C8 — queda e retomada SM: o handshake de
    // retomada é do próprio transporte do Cochicho.
    r.passo("C8", Via::C2s, |e| {
        let mut sm = e.conectar("alice", "sm")?;
        sm.enviar("<enable xmlns='urn:xmpp:sm:3' resume='true'/>")?;
        let previd = loop {
            match sm.proximo(PRAZO)? {
                EventoPonta::Ativado {
                    id: Some(id),
                    retomavel: true,
                } => break id,
                EventoPonta::Ativado { .. } => {
                    return Err("SM ativado sem id retomável".to_string());
                }
                EventoPonta::Caiu(erro) => return Err(format!("o fio caiu no enable: {erro}")),
                EventoPonta::Esgotado => return Err("sem <enabled/> no prazo".to_string()),
                _ => {}
            }
        };
        let jid_sm = sm.jid_completo.clone();
        let bob = e.bob.as_mut().unwrap();
        bob.enviar_mensagem("alice@alfa.test/sm", "primeira da queda")
            .map_err(erro_agente)?;
        sm.esperar_stanza(|x| x.contains("primeira da queda"), PRAZO)?;
        bob.enviar_mensagem("alice@alfa.test/sm", "segunda da queda")
            .map_err(erro_agente)?;
        sm.esperar_stanza(|x| x.contains("segunda da queda"), PRAZO)?;
        sm.enviar("<a xmlns='urn:xmpp:sm:3' h='1'/>")?;
        sm.derrubar()?;
        let ausente = sm.encerrar();
        e.pontas_ausentes = e.pontas_ausentes && ausente;
        std::thread::sleep(Duration::from_millis(600));
        let mut retomada = SessaoCochicho::retomar(
            &e.artefato,
            &format!("alice@{DOMINIO}"),
            SENHA,
            &e.endpoint,
            &e.ca_der,
            &RetomadaSm {
                previd,
                h: 1,
                jid_completo: jid_sm,
            },
        )?;
        match retomada.proximo(PRAZO)? {
            EventoPonta::Retomado { .. } => {}
            outro => return Err(format!("retomada sem <resumed>: {outro:?}")),
        }
        retomada.esperar_stanza(|x| x.contains("segunda da queda"), PRAZO)?;
        // A janela depois do reenvio aceita as nonzas
        // de SM: reenviada a não confirmada, o
        // servidor pede um ack novo (`<r/>`) pra
        // ressincronizar o contador — tráfego
        // legítimo da XEP-0198, provado na sonda do
        // diagnóstico do C8 (a retomada traz a stanza
        // uma vez e um PedidoAck; o controle com o
        // agente validador reenvia exatamente uma).
        // Cópia a mais de verdade é outra stanza:
        // essa reprova. A ponta suja a sessão no
        // primeiro prazo estourado, então a janela
        // anda em fatias e fecha no primeiro
        // Esgotado.
        let inicio = std::time::Instant::now();
        loop {
            let restante = Duration::from_secs(3).saturating_sub(inicio.elapsed());
            if restante.is_zero() {
                break;
            }
            match retomada.proximo(restante.min(Duration::from_millis(500)))? {
                EventoPonta::Esgotado => break,
                EventoPonta::PedidoAck | EventoPonta::Ack { .. } => continue,
                EventoPonta::Stanza(xml) => {
                    return Err(format!(
                        "a retomada reenviou além da não confirmada: {xml}"
                    ));
                }
                outro => {
                    return Err(format!(
                        "a retomada trouxe evento além da não confirmada: {outro:?}"
                    ));
                }
            }
        }
        let ausente = retomada.encerrar();
        e.pontas_ausentes = e.pontas_ausentes && ausente;
        Ok("retomada pelo transporte do Cochicho: <resumed/> no conectar e só a não confirmada reenviada".to_string())
    });

    // A família OMEMO (ticket #57): o device do
    // núcleo dirigido pela ponta, contra o Prosody
    // descartável. O desenho mora em docs/cochicho.md.
    const NS_AXOLOTL: &str = "eu.siacs.conversations.axolotl";

    // OM1 — a alice publica a própria devicelist e o
    // bundle via PEP, pelo device da ponta. Fixture
    // do conflict: uma sessão como a própria alice
    // cria antes o nó devicelist com publish-options
    // divergentes (max_items=5 contra o 1 da forma do
    // núcleo) — o publish da ponta só pousa
    // republicando sem opções. A prova é a leitura
    // por terceiro: a ponta do bob lê os dois nós.
    r.passo("OM1", Via::C2s, |e| {
        let alice = e.alice.as_mut().unwrap();
        let id = alice.omemo_iniciar()?;
        e.alice_device = Some(id);
        let mut fixture = e.conectar("alice", "fixture")?;
        fixture.enviar(&format!(
            "<iq xmlns='jabber:client' type='set' id='fixture-devicelist-1' to='alice@{DOMINIO}'><pubsub xmlns='http://jabber.org/protocol/pubsub'><publish node='{NS_AXOLOTL}.devicelist'><item id='current'><list xmlns='{NS_AXOLOTL}'><device id='{id}'/></list></item></publish><publish-options><x xmlns='jabber:x:data' type='submit'><field var='FORM_TYPE' type='hidden'><value>http://jabber.org/protocol/pubsub#publish-options</value></field><field var='pubsub#access_model'><value>open</value></field><field var='pubsub#persist_items'><value>true</value></field><field var='pubsub#max_items'><value>5</value></field></x></publish-options></pubsub></iq>"
        ))?;
        let resp_fixture = fixture
            .esperar_stanza(|x| x.contains("<iq") && x.contains("fixture-devicelist-1"), PRAZO)
            .map_err(|erro| format!("fixture do nó divergente sem resposta: {erro}"))
            .and_then(|resp| {
                if eh_resultado(&resp, "fixture-devicelist-1") {
                    Ok(resp)
                } else {
                    Err(format!("a fixture do nó divergente foi recusada: {resp}"))
                }
            });
        let ausente = fixture.encerrar();
        e.pontas_ausentes = e.pontas_ausentes && ausente;
        resp_fixture?;
        let alice = e.alice.as_mut().unwrap();
        let (modo_dl, modo_bundle) = alice.omemo_publicar()?;
        if modo_dl != "sem-opcoes-apos-conflict" {
            return Err(format!(
                "o publish da devicelist não tomou o caminho do conflict medido no lauda#270: veio {modo_dl}"
            ));
        }
        let mut bob_ponta = e.conectar("bob", "omemo")?;
        // Presença com prioridade alta: sem presença
        // inicial o recurso não é disponível e o
        // servidor não entrega mensagem pro JID bare
        // nele (RFC 6121) — é a régua do C3; a
        // prioridade maior que a do agente faz a
        // entrega do OM3 cair nesta ponta.
        bob_ponta.enviar(
            "<presence xmlns='jabber:client'><priority>10</priority></presence>",
        )?;
        bob_ponta.enviar(&format!(
            "<iq xmlns='jabber:client' type='get' id='le-devicelist-alice' to='alice@{DOMINIO}'><pubsub xmlns='http://jabber.org/protocol/pubsub'><items node='{NS_AXOLOTL}.devicelist'/></pubsub></iq>"
        ))?;
        let leitura = bob_ponta
            .esperar_stanza(|x| eh_resultado(x, "le-devicelist-alice"), PRAZO)
            .map_err(|erro| format!("lendo a devicelist da alice como terceiro: {erro}"))?;
        if !(leitura.contains(&format!("id='{id}'")) || leitura.contains(&format!("id=\"{id}\""))) {
            return Err(format!(
                "a devicelist lida por terceiro não traz o device {id} da ponta: {leitura}"
            ));
        }
        bob_ponta.enviar(&format!(
            "<iq xmlns='jabber:client' type='get' id='le-bundle-alice' to='alice@{DOMINIO}'><pubsub xmlns='http://jabber.org/protocol/pubsub'><items node='{NS_AXOLOTL}.bundles:{id}'/></pubsub></iq>"
        ))?;
        let leitura_bundle = bob_ponta
            .esperar_stanza(|x| eh_resultado(x, "le-bundle-alice"), PRAZO)
            .map_err(|erro| format!("lendo o bundle da alice como terceiro: {erro}"))?;
        if !(leitura_bundle.contains("<bundle") && leitura_bundle.contains("identityKey")) {
            return Err(format!(
                "o bundle lido por terceiro não é um bundle OMEMO: {leitura_bundle}"
            ));
        }
        e.bob_ponta = Some(bob_ponta);
        Ok(format!(
            "device {id} da alice publicado via PEP pelo caminho do conflict (devicelist {modo_dl}, bundle {modo_bundle}); devicelist e bundle legíveis por terceiro no fio"
        ))
    });

    // OM2 — a ponta do bob publica a dele; a própria
    // ponta do bob republica a devicelist com o item
    // sob id arbitrário (a leitura não pode filtrar
    // por `current`); a ponta da alice lê o contato
    // pelo OMEMO_LER e abre a sessão pelo bundle.
    r.passo("OM2", Via::C2s, |e| {
        let bob_ponta = e.bob_ponta.as_mut().unwrap();
        let id_bob = bob_ponta.omemo_iniciar()?;
        e.bob_device = Some(id_bob);
        let (modo_dl_bob, _) = bob_ponta.omemo_publicar()?;
        bob_ponta.enviar(&format!(
            "<iq xmlns='jabber:client' type='set' id='fixture-id-arbitrario' to='bob@{DOMINIO}'><pubsub xmlns='http://jabber.org/protocol/pubsub'><publish node='{NS_AXOLOTL}.devicelist'><item id='id-arbitrario-57'><list xmlns='{NS_AXOLOTL}'><device id='{id_bob}'/></list></item></publish></pubsub></iq>"
        ))?;
        bob_ponta.esperar_stanza(|x| eh_resultado(x, "fixture-id-arbitrario"), PRAZO)?;
        let alice = e.alice.as_mut().unwrap();
        let (ids, sem_sessao) = alice.omemo_ler(&format!("bob@{DOMINIO}"))?;
        if ids != vec![id_bob] {
            return Err(format!(
                "a devicelist lida do bob devia trazer só o device {id_bob} dele, veio {ids:?}"
            ));
        }
        if !sem_sessao.is_empty() {
            return Err(format!(
                "devices do bob ficaram sem sessão depois da leitura dos bundles: {sem_sessao:?}"
            ));
        }
        Ok(format!(
            "a alice leu a devicelist do bob ({id_bob}, publish {modo_dl_bob}) mesmo com o item sob id arbitrário, registrou o bundle e abriu a sessão X3DH — nenhum device sem sessão"
        ))
    });

    // OM3 — sessão OMEMO: a ponta da alice cifra, o
    // fio só mostra o cifrado, a ponta do bob decifra.
    r.passo("OM3", Via::C2s, |e| {
        let texto = "segredo da rodada omemo";
        let id_bob = e.bob_device.expect("device do bob medido no OM2");
        let alice = e.alice.as_mut().unwrap();
        let (stanza, contato) = alice.omemo_cifrar(&format!("bob@{DOMINIO}"), "omemo-1", texto)?;
        if !contato.contains(&id_bob) {
            return Err(format!(
                "a cobertura da cifra não nomeia o device {id_bob} do bob: {contato:?}"
            ));
        }
        if !(stanza.contains(NS_AXOLOTL) && stanza.contains("<encrypted")) {
            return Err(format!("a stanza cifrada não é OMEMO legado: {stanza}"));
        }
        if stanza.contains(texto) {
            return Err("a stanza cifrada carrega o texto em claro".to_string());
        }
        alice.enviar(&stanza)?;
        let bob_ponta = e.bob_ponta.as_mut().unwrap();
        let recebida = bob_ponta.esperar_stanza(|x| x.contains("<encrypted"), PRAZO)?;
        let claro = bob_ponta.omemo_decifrar(&format!("alice@{DOMINIO}"), &recebida)?;
        if claro != texto {
            return Err(format!(
                "o texto decifrado na ponta do bob difere do cifrado: {claro:?}"
            ));
        }
        Ok(format!(
            "sessão OMEMO ponta a ponta: a alice cifrou pro device {id_bob} do bob (cobertura {contato:?}), o fio só mostrou <encrypted> no namespace legado e a ponta do bob decifrou o texto idêntico"
        ))
    });

    encerrar(r, "c2s:cochicho×prosody", sut)
}

/// A trilha sem transporte comum: Cochicho ×
/// Burburinho. Nenhuma instância é provisionada — a
/// evidência é a declaração dos dois lados.
pub fn burburinho() -> TrilhaResultado {
    let mut celulas = vec![Celula {
        funcao: "C1",
        via: Via::C2s,
        resultado: Resultado::NaoSuportado(
            "sem transporte comum: o Burburinho declara BOSH/WebSocket no horizonte (docs/desenho.md dele, decisão 5) e o Cochicho só fala WebSocket RFC 7395 (cochicho-core, lauda#269)".to_string(),
        ),
        evidencia: "as declarações dos dois SUTs, conferidas nas fontes".to_string(),
    }];
    for f in ["C2", "C3", "C4", "C5", "C6", "C7", "C8"] {
        celulas.push(Celula {
            funcao: f,
            via: Via::C2s,
            resultado: Resultado::NaoExecutado,
            evidencia: "a trilha parou na pré-condição do C1: sem transporte comum".to_string(),
        });
    }
    TrilhaResultado {
        nome: "c2s:cochicho×burburinho".to_string(),
        sut: "Cochicho (cochicho-core do Lauda, commit pinado) × Burburinho (sem via WebSocket)"
            .to_string(),
        celulas,
        logs: Vec::new(),
        disco: None,
        desmontagem: None,
    }
}

/// A trilha via Sereno: no modo bouncer, quem segura
/// a sessão e cifra é o Sereno — que ainda não tem
/// implementação. As células aguardam o SUT com o
/// gate nomeado.
pub fn via_sereno() -> TrilhaResultado {
    // A trilha executada do #13: o Prosody descartável
    // sobe, a sonda do Sereno mede o artefato como
    // processo, e as células registram o aguardando
    // SUT com a evidência medida — não mais a
    // declaração seca do #12.
    let nome = "c2s:cochicho-via-sereno";
    let artefato = match crate::sereno::preparar_artefato() {
        Ok(a) => a,
        Err(e) => {
            return TrilhaResultado {
                nome: nome.to_string(),
                sut: "Cochicho via Sereno (artefato não preparado)".to_string(),
                celulas: vec![Celula::falha(
                    "C1",
                    Via::C2s,
                    format!("preparo do artefato do Sereno: {e}"),
                )],
                logs: Vec::new(),
                disco: None,
                desmontagem: None,
            };
        }
    };
    let commit_curto = artefato.commit[..12].to_string();
    let mut d = ProsodyDriver::novo();
    if let Err(e) = d.provisionar(&pedido_ws()) {
        return TrilhaResultado {
            nome: nome.to_string(),
            sut: format!("Cochicho via Sereno (commit {commit_curto})"),
            celulas: vec![Celula::falha(
                "C1",
                Via::C2s,
                format!("provisionar o Prosody da trilha: {e:?}"),
            )],
            logs: Vec::new(),
            disco: None,
            desmontagem: None,
        };
    }
    let sonda = crate::sereno::SondaSereno::subir(&artefato);
    let (rel, sonda) = match sonda {
        Ok(s) => (s.relatorio(), Some(s)),
        Err(e) => {
            let logs = d.coletar_logs().unwrap_or_default();
            let _ = d.desmontar();
            return TrilhaResultado {
                nome: nome.to_string(),
                sut: format!("Cochicho via Sereno (commit {commit_curto})"),
                celulas: vec![Celula::falha(
                    "C1",
                    Via::C2s,
                    format!("a sonda do Sereno não subiu: {e}"),
                )],
                logs,
                disco: None,
                desmontagem: None,
            };
        }
    };
    let evidencia = format!(
        "sonda do Sereno no commit {commit_curto}: banner {:?}; código de saída {:?}; ficou de pé: {}; escutas: {:?}",
        rel.banner, rel.codigo_saida, rel.ficou_de_pe, rel.portas_escutando
    );
    let detalhe = "a remedição do #55 mediu o bouncer no commit atual da main: o store (sereno#8) e o transporte (sereno#9) estão entregues e fechados como módulos, mas o binário ainda só exercita o boot do store e sai — falta o serviço montado (API e sessão) pra segurar a coreografia, e essa implementação não tem ticket aberto no repo do Sereno".to_string();
    let mut celulas: Vec<Celula> = [
        "C1", "C2", "C3", "C4", "C5", "C6", "C7", "C8", "OM1", "OM2", "OM3",
    ]
    .into_iter()
    .map(|f| Celula {
        funcao: f,
        via: Via::C2s,
        resultado: Resultado::AguardandoSut(detalhe.clone()),
        evidencia: evidencia.clone(),
    })
    .collect();
    let prova_sonda = sonda.map(|s| s.desmontar());
    let logs = d.coletar_logs().unwrap_or_default();
    let prova_prosody = d.desmontar();
    let (desmontagem, falha) = match (&prova_sonda, &prova_prosody) {
        (Some(Ok(ps)), Ok(pp)) => {
            let texto = format!("sereno: {ps:?}; prosody: {pp:?}");
            let falha = if ps.completa() && pp.completa() {
                None
            } else {
                Some(format!(
                    "prova de desmontagem incompleta: sereno {ps:?}, prosody {pp:?}"
                ))
            };
            (Some(texto), falha)
        }
        _ => (
            None,
            Some(format!(
                "desmontagem falhou: sonda {prova_sonda:?}, prosody {prova_prosody:?}"
            )),
        ),
    };
    if let Some(f) = falha {
        celulas.push(Celula::falha("desmontar", Via::Contrato, f));
    }
    TrilhaResultado {
        nome: nome.to_string(),
        sut: format!(
            "Cochicho via Sereno {commit_curto} (bouncer medido pela sonda) × Prosody 0.12.4-1build3 (pinado)"
        ),
        celulas,
        logs,
        disco: None,
        desmontagem,
    }
}
