//! A trilha MUC (ticket #27, medição do degrau
//! inteiro no #56): as linhas MUC1–MUC8 contra o
//! Burburinho descartável, todas medidas no fio no
//! commit do degrau 4 completo (burburinho#72–#79,
//! aceite dele no #80). O desenho mora em
//! `docs/muc.md`.

use super::{Celula, Roteiro, TrilhaResultado, Via};
use crate::agente::{Agente, ConfigConexao, ErroAgente, occupant_id_de, occupant_id_opaco};
use crate::burburinho::BurburinhoDriver;
use crate::driver::{Capacidades, CenarioCertificado, Driver, Pedido};
use std::time::Duration;

const SENHA: &str = "senha-de-bancada";
const DOMINIO: &str = "alfa.test";
const SERVICO: &str = "conference.alfa.test";
const SALA1: &str = "sala-um@conference.alfa.test";
const SALA2: &str = "sala-dois@conference.alfa.test";
const SALA4: &str = "papo@conference.alfa.test";
const SALA5: &str = "clube@conference.alfa.test";
const SALA6: &str = "festa@conference.alfa.test";
const SALA7: &str = "diario@conference.alfa.test";
const SALA8: &str = "espelho@conference.alfa.test";
const SALA8B: &str = "outro@conference.alfa.test";

fn erro_agente(e: ErroAgente) -> String {
    format!("{e:?}")
}

struct EstadoMuc {
    d: BurburinhoDriver,
    alice: Option<Agente>,
    bob: Option<Agente>,
}

impl EstadoMuc {
    fn cfg(&self, usuario: &str, recurso: &str) -> ConfigConexao {
        let e = self.d.enderecos().expect("enderecos");
        ConfigConexao {
            host: "127.0.0.1".to_string(),
            porta: e.c2s_starttls.expect("porta c2s"),
            dominio: DOMINIO.to_string(),
            usuario: usuario.to_string(),
            senha: SENHA.to_string(),
            recurso: recurso.to_string(),
            ca_der: self.d.ca_der(),
            sm: false,
            timeout: Duration::from_secs(10),
        }
    }

    /// A conexão com a régua do burburinho#65, como na
    /// trilha c2s: repete só a falha de handshake.
    fn conectar(&self, usuario: &str, recurso: &str) -> Result<Agente, String> {
        let mut tentativas = 0;
        loop {
            tentativas += 1;
            match Agente::conectar_starttls(&self.cfg(usuario, recurso)) {
                Ok(a) => return Ok(a),
                Err(e) if tentativas < 5 && format!("{e}").contains("handshake TLS falhou") => {
                    continue;
                }
                Err(e) => {
                    return Err(format!(
                        "conectar {usuario}/{recurso} (tentativa {tentativas}): {e}"
                    ));
                }
            }
        }
    }
}

fn fechar(
    r: Roteiro<EstadoMuc>,
    sut: String,
    logs: Vec<crate::driver::LinhaLog>,
    prova: Result<crate::driver::ProvaDesmontagem, crate::driver::ErroDriver>,
) -> TrilhaResultado {
    let mut r = r;
    let (desmontagem, prova_falha) = match &prova {
        Ok(p) => (
            Some(format!("{p:?}")),
            if p.completa() {
                None
            } else {
                Some(format!("prova de desmontagem incompleta: {p:?}"))
            },
        ),
        Err(e) => (None, Some(format!("desmontar falhou: {e:?}"))),
    };
    if let Some(f) = prova_falha {
        r.celulas.push(Celula::falha("desmontar", Via::Contrato, f));
    }
    TrilhaResultado {
        nome: "c2s:burburinho-muc".to_string(),
        sut,
        celulas: r.celulas,
        logs,
        disco: None,
        desmontagem,
    }
}

/// O commit do SUT desta trilha: a main do Burburinho
/// com o degrau 4 completo (burburinho#72–#79
/// mergeados e o aceite do degrau, o #80 dele,
/// fechado no PR #95). O pino global do driver é
/// anterior ao degrau — lá as salas nem existem —
/// então a trilha usa a sobreposição que o próprio
/// driver oferece (`E2E_BURBURINHO_COMMIT`), sem
/// tocar no pino das outras trilhas: cada trilha mede
/// a versão que o seu placar declara.
const COMMIT_DEGRAU4: &str = "f9d22e2f30cd98affda679b48dea41b2ef3e093d";

pub fn burburinho_muc() -> TrilhaResultado {
    // A sobreposição é do processo: vale só durante o
    // provisionamento desta trilha e é desfeita em
    // seguida — o artefato preparado fica no driver.
    let sobrescreveu = std::env::var_os("E2E_BURBURINHO_COMMIT").is_none();
    if sobrescreveu {
        // SAFETY: a rodada é sequencial por desenho do
        // runner; nenhum outro fio lê o ambiente aqui.
        unsafe { std::env::set_var("E2E_BURBURINHO_COMMIT", COMMIT_DEGRAU4) };
    }
    let resultado = burburinho_muc_no_commit();
    if sobrescreveu {
        // SAFETY: idem — restaura o ambiente da rodada.
        unsafe { std::env::remove_var("E2E_BURBURINHO_COMMIT") };
    }
    resultado
}

fn burburinho_muc_no_commit() -> TrilhaResultado {
    let mut d = BurburinhoDriver::novo();
    let pedido = Pedido {
        dominio: DOMINIO.to_string(),
        cenario: CenarioCertificado::CaBancada,
        capacidades: Capacidades {
            mam: true,
            carbons: true,
            stream_management: true,
            dialback: true,
            websocket: false,
            direct_tls: true,
            pep: false,
        },
    };
    let setup = d
        .provisionar(&pedido)
        .and_then(|_| d.criar_conta("alice", SENHA))
        .and_then(|_| d.criar_conta("bob", SENHA));
    let commit = d
        .commit_sob_teste()
        .map(|c| c.to_string())
        .unwrap_or_else(|| "desconhecido".to_string());
    let sut = format!("Burburinho (commit {commit})");
    let mut r = Roteiro::novo(EstadoMuc {
        d,
        alice: None,
        bob: None,
    });
    if let Err(e) = setup {
        r.passo("MUC1", Via::C2s, move |_| Err(format!("setup: {e:?}")));
        for f in ["MUC2", "MUC3", "MUC4", "MUC5", "MUC6", "MUC7", "MUC8"] {
            r.passo(f, Via::C2s, |_| Ok(String::new()));
        }
        let logs = r.estado.d.coletar_logs().unwrap_or_default();
        let prova = r.estado.d.desmontar();
        return fechar(r, sut, logs, prova);
    }

    r.passo("MUC1", Via::C2s, |e| {
        let alice = e.conectar("alice", "celular")?;
        e.alice = Some(alice);
        let alice = e.alice.as_mut().unwrap();
        let (_, itens_dominio) = alice
            .consultar_disco_dominio(DOMINIO)
            .map_err(erro_agente)?;
        if !itens_dominio.contains(SERVICO) {
            return Err(format!(
                "o serviço de salas {SERVICO} não aparece nos itens do domínio: {itens_dominio}"
            ));
        }
        let (info, _) = alice
            .consultar_disco_servico(SERVICO)
            .map_err(erro_agente)?;
        if !info.contains("http://jabber.org/protocol/muc") {
            return Err(format!(
                "o serviço {SERVICO} não anuncia a capacidade de MUC: {info}"
            ));
        }
        Ok(format!(
            "serviço {SERVICO} nos itens do domínio e anunciando MUC no disco#info"
        ))
    });

    r.passo("MUC2", Via::C2s, |e| {
        let bob = e.conectar("bob", "celular")?;
        e.bob = Some(bob);
        let alice = e.alice.as_mut().unwrap();
        alice.entrar_sala(SALA1, "alice").map_err(erro_agente)?;
        let bob = e.bob.as_mut().unwrap();
        bob.entrar_sala(SALA1, "bob").map_err(erro_agente)?;
        // O conteúdo da presença recebida é conferido,
        // não só a chegada: é ele que diz de quem é.
        let vista = bob
            .esperar_ocupante(SALA1, "alice", None)
            .map_err(erro_agente)?;
        if !vista.contains(&format!("{SALA1}/alice")) {
            return Err(format!("a presença vista pelo bob não é da alice: {vista}"));
        }
        let alice = e.alice.as_mut().unwrap();
        let vista = alice
            .esperar_ocupante(SALA1, "bob", None)
            .map_err(erro_agente)?;
        if !vista.contains(&format!("{SALA1}/bob")) {
            return Err(format!("a presença vista pela alice não é do bob: {vista}"));
        }
        let bob = e.bob.as_mut().unwrap();
        let eco = bob.sair_sala(SALA1, "bob").map_err(erro_agente)?;
        if !eco.contains(&format!("{SALA1}/bob")) || !eco.contains("unavailable") {
            return Err(format!("o eco da saída do bob veio errado: {eco}"));
        }
        let alice = e.alice.as_mut().unwrap();
        let vista = alice
            .esperar_ocupante(SALA1, "bob", Some("unavailable"))
            .map_err(erro_agente)?;
        if !vista.contains(&format!("{SALA1}/bob")) || !vista.contains("unavailable") {
            return Err(format!("a saída anunciada pra alice veio errada: {vista}"));
        }
        Ok("alice e bob se veem como ocupantes; a saída do bob é anunciada".to_string())
    });

    r.passo("MUC3", Via::C2s, |e| {
        {
            let alice = e.alice.as_mut().unwrap();
            alice.entrar_sala(SALA2, "alice").map_err(erro_agente)?;
            let form = alice.pedir_configuracao(SALA2).map_err(erro_agente)?;
            if !form.contains("muc#roomconfig") {
                return Err(format!(
                    "o formulário do dono não é o muc#roomconfig: {form}"
                ));
            }
            alice.tornar_persistente(SALA2).map_err(erro_agente)?;
            alice.sair_sala(SALA2, "alice").map_err(erro_agente)?;
        }
        // Todos fora e a dona desconectada: sala
        // persistente continua existindo e listada.
        if let Some(mut alice) = e.alice.take() {
            alice.sair().map_err(erro_agente)?;
        }
        let bob = e.bob.as_mut().unwrap();
        let (_, itens) = bob.consultar_disco_servico(SERVICO).map_err(erro_agente)?;
        if !itens.contains(SALA2) {
            return Err(format!(
                "a sala persistente {SALA2} sumiu dos itens do serviço: {itens}"
            ));
        }
        bob.entrar_sala(SALA2, "bob").map_err(erro_agente)?;
        Ok("sala persistente sobrevive sem ocupantes, segue listada e aceita entrada".to_string())
    });

    r.passo("MUC4", Via::C2s, |e| {
        // Sessões novas pros dois: a do MUC3 encerrou a
        // alice e deixou o bob dentro da sala-dois.
        let alice = e.conectar("alice", "celular")?;
        e.alice = Some(alice);
        if let Some(mut b) = e.bob.take() {
            let _ = b.sair();
        }
        let bob = e.conectar("bob", "celular")?;
        e.bob = Some(bob);
        let alice = e.alice.as_mut().unwrap();
        alice.entrar_sala(SALA4, "alice").map_err(erro_agente)?;
        let bob = e.bob.as_mut().unwrap();
        bob.entrar_sala(SALA4, "bob").map_err(erro_agente)?;
        let alice = e.alice.as_mut().unwrap();
        alice.enviar_grupo(SALA4, "oi gente").map_err(erro_agente)?;
        let bob = e.bob.as_mut().unwrap();
        let reflexo = bob
            .esperar_grupo(SALA4, "alice", "oi gente")
            .map_err(erro_agente)?;
        if !reflexo.contains(&format!("{SALA4}/alice")) {
            return Err(format!("a reflexão pro bob não veio da alice: {reflexo}"));
        }
        let alice = e.alice.as_mut().unwrap();
        alice
            .esperar_grupo(SALA4, "alice", "oi gente")
            .map_err(erro_agente)?;
        let bob = e.bob.as_mut().unwrap();
        bob.sair_sala(SALA4, "bob").map_err(erro_agente)?;
        let alice = e.alice.as_mut().unwrap();
        alice
            .enviar_grupo(SALA4, "fala do meio")
            .map_err(erro_agente)?;
        alice
            .esperar_grupo(SALA4, "alice", "fala do meio")
            .map_err(erro_agente)?;
        let bob = e.bob.as_mut().unwrap();
        bob.entrar_sala(SALA4, "bob").map_err(erro_agente)?;
        let historico = bob
            .esperar_historico(SALA4, "alice", &["oi gente", "fala do meio"])
            .map_err(erro_agente)?;
        if historico.len() != 2 || !historico.iter().all(|h| h.contains("<delay")) {
            return Err(format!("o histórico ao entrar veio errado: {historico:?}"));
        }
        Ok(
            "fala de grupo refletida pros ocupantes e histórico ao entrar com <delay>, em ordem"
                .to_string(),
        )
    });

    r.passo("MUC5", Via::C2s, |e| {
        let alice = e.alice.as_mut().unwrap();
        alice.entrar_sala(SALA5, "alice").map_err(erro_agente)?;
        alice
            .configurar_sala(SALA5, &[("muc#roomconfig_membersonly", "1")])
            .map_err(erro_agente)?;
        let bob = e.bob.as_mut().unwrap();
        let tentativa = bob.tentar_entrar_sala(SALA5, "bob").map_err(erro_agente)?;
        if !tentativa.contains("registration-required") {
            return Err(format!(
                "o sem-vínculo devia ser recusado com registration-required: {tentativa}"
            ));
        }
        let alice = e.alice.as_mut().unwrap();
        alice
            .definir_afiliacao(SALA5, "bob@alfa.test", "member")
            .map_err(erro_agente)?;
        let bob = e.bob.as_mut().unwrap();
        let entrada = bob.entrar_sala(SALA5, "bob").map_err(erro_agente)?;
        if !entrada.contains("affiliation='member'") {
            return Err(format!(
                "o bob devia entrar como membro: {entrada}"
            ));
        }
        let negado = bob
            .tentar_definir_papel(SALA5, "alice", "none")
            .map_err(erro_agente)?;
        if !negado.contains("forbidden") {
            return Err(format!(
                "a participante sem privilégio devia receber forbidden ao expulsar: {negado}"
            ));
        }
        let alice = e.alice.as_mut().unwrap();
        let kick = alice
            .tentar_definir_papel(SALA5, "bob", "none")
            .map_err(erro_agente)?;
        if kick.contains("type='error'") {
            return Err(format!("o kick da dona foi recusado: {kick}"));
        }
        let bob = e.bob.as_mut().unwrap();
        let saida = bob
            .esperar_ocupante(SALA5, "bob", Some("unavailable"))
            .map_err(erro_agente)?;
        if !saida.contains("307") {
            return Err(format!(
                "a saída do kick devia carregar o código 307: {saida}"
            ));
        }
        bob.entrar_sala(SALA5, "bob").map_err(erro_agente)?;
        Ok("sala só de membros recusa sem vínculo, o muc#admin concede, forbidden sem privilégio e kick 307 sem banir".to_string())
    });

    r.passo("MUC6", Via::C2s, |e| {
        let alice = e.alice.as_mut().unwrap();
        alice.anunciar_presenca().map_err(erro_agente)?;
        alice.entrar_sala(SALA6, "alice").map_err(erro_agente)?;
        let bob = e.bob.as_mut().unwrap();
        bob.anunciar_presenca().map_err(erro_agente)?;
        let alice = e.alice.as_mut().unwrap();
        alice
            .convidar_mediado(SALA6, "bob@alfa.test", "vem pra festa")
            .map_err(erro_agente)?;
        let bob = e.bob.as_mut().unwrap();
        let convite = bob
            .esperar_convite_mediado(SALA6, "alice@alfa.test")
            .map_err(erro_agente)?;
        if !convite.contains("vem pra festa") {
            return Err(format!(
                "o convite mediado perdeu o motivo: {convite}"
            ));
        }
        bob.recusar_convite(SALA6, "alice@alfa.test", "hoje nao")
            .map_err(erro_agente)?;
        let alice = e.alice.as_mut().unwrap();
        let recusa = alice
            .esperar_recusa(SALA6, "bob@alfa.test")
            .map_err(erro_agente)?;
        if !recusa.contains("hoje nao") {
            return Err(format!("a recusa perdeu o motivo: {recusa}"));
        }
        alice
            .configurar_sala(SALA6, &[("muc#roomconfig_membersonly", "1")])
            .map_err(erro_agente)?;
        let bob = e.bob.as_mut().unwrap();
        let tentativa = bob.tentar_entrar_sala(SALA6, "bob").map_err(erro_agente)?;
        if !tentativa.contains("registration-required") {
            return Err(format!(
                "sem convite, a sala só de membros devia recusar o bob: {tentativa}"
            ));
        }
        let alice = e.alice.as_mut().unwrap();
        alice
            .convidar_mediado(SALA6, "bob@alfa.test", "agora vai")
            .map_err(erro_agente)?;
        let bob = e.bob.as_mut().unwrap();
        bob.esperar_convite_mediado(SALA6, "alice@alfa.test")
            .map_err(erro_agente)?;
        let entrada = bob.entrar_sala(SALA6, "bob").map_err(erro_agente)?;
        if !entrada.contains("affiliation='member'") {
            return Err(format!(
                "o convite mediado devia destravar a entrada como membro: {entrada}"
            ));
        }
        let alice = e.alice.as_mut().unwrap();
        alice
            .convidar_direto("bob@alfa.test", SALA6)
            .map_err(erro_agente)?;
        let bob = e.bob.as_mut().unwrap();
        bob.esperar_convite_direto("alice@alfa.test", SALA6)
            .map_err(erro_agente)?;
        Ok("mediado entregue pela sala, recusa de volta, convite destrava a sala só de membros e direto intacto no 1:1".to_string())
    });

    r.passo("MUC7", Via::C2s, |e| {
        let alice = e.alice.as_mut().unwrap();
        alice.entrar_sala(SALA7, "alice").map_err(erro_agente)?;
        let bob = e.bob.as_mut().unwrap();
        bob.entrar_sala(SALA7, "bob").map_err(erro_agente)?;
        let alice = e.alice.as_mut().unwrap();
        alice.enviar_grupo(SALA7, "fala-um").map_err(erro_agente)?;
        alice
            .esperar_grupo(SALA7, "alice", "fala-um")
            .map_err(erro_agente)?;
        let bob = e.bob.as_mut().unwrap();
        bob.esperar_grupo(SALA7, "alice", "fala-um")
            .map_err(erro_agente)?;
        bob.enviar_grupo(SALA7, "fala-dois").map_err(erro_agente)?;
        bob.esperar_grupo(SALA7, "bob", "fala-dois")
            .map_err(erro_agente)?;
        let alice = e.alice.as_mut().unwrap();
        alice
            .esperar_grupo(SALA7, "bob", "fala-dois")
            .map_err(erro_agente)?;
        let bob = e.bob.as_mut().unwrap();
        let arquivo = bob.consultar_arquivo_sala(SALA7).map_err(erro_agente)?;
        let tudo = arquivo.resultados.join("\n");
        if arquivo.contagem != 2
            || arquivo.resultados.len() != 2
            || !tudo.contains("fala-um")
            || !tudo.contains("fala-dois")
            || !tudo.contains("<forwarded")
            || !tudo.contains("<delay")
        {
            return Err(format!(
                "o arquivo da sala veio errado (contagem {}): {tudo}",
                arquivo.contagem
            ));
        }
        bob.sair_sala(SALA7, "bob").map_err(erro_agente)?;
        match bob.consultar_arquivo_sala(SALA7) {
            Err(erro) if erro.evidencia().contains("forbidden") => {}
            Ok(_) => {
                return Err(
                    "o ex-ocupante consultou o arquivo da sala e não devia".to_string(),
                );
            }
            Err(erro) => {
                return Err(format!(
                    "a consulta do ex-ocupante devia ser forbidden, veio: {erro}"
                ));
            }
        }
        Ok("MAM endereçado à sala devolve as falas à ocupante e forbidden sem conteúdo a quem saiu".to_string())
    });

    r.passo("MUC8", Via::C2s, |e| {
        let alice = e.alice.as_mut().unwrap();
        let propria = alice.entrar_sala(SALA8, "alice").map_err(erro_agente)?;
        let id_alice = occupant_id_de(&propria)
            .ok_or_else(|| format!("a presença da alice não carrega occupant-id: {propria}"))?;
        if !occupant_id_opaco(&id_alice) {
            return Err(format!(
                "o occupant-id da alice não é opaco (64 hex): {id_alice}"
            ));
        }
        let bob = e.bob.as_mut().unwrap();
        let dele = bob.entrar_sala(SALA8, "bob").map_err(erro_agente)?;
        let id_bob = occupant_id_de(&dele)
            .ok_or_else(|| format!("a presença do bob não carrega occupant-id: {dele}"))?;
        if id_bob == id_alice {
            return Err("o occupant-id do bob é igual ao da alice na mesma sala".to_string());
        }
        let alice = e.alice.as_mut().unwrap();
        alice
            .enviar_grupo(SALA8, "quem sou eu")
            .map_err(erro_agente)?;
        let bob = e.bob.as_mut().unwrap();
        let reflexo = bob
            .esperar_grupo(SALA8, "alice", "quem sou eu")
            .map_err(erro_agente)?;
        let id_reflexo = occupant_id_de(&reflexo)
            .ok_or_else(|| format!("a reflexão não carrega occupant-id: {reflexo}"))?;
        if id_reflexo != id_alice {
            return Err(format!(
                "o occupant-id da reflexão ({id_reflexo}) difere do da presença ({id_alice})"
            ));
        }
        let alice = e.alice.as_mut().unwrap();
        alice.sair_sala(SALA8, "alice").map_err(erro_agente)?;
        let mut alice2 = e.conectar("alice", "tablet")?;
        let volta = alice2.entrar_sala(SALA8, "alice2").map_err(erro_agente)?;
        let id_volta = occupant_id_de(&volta)
            .ok_or_else(|| format!("a volta da alice não carrega occupant-id: {volta}"))?;
        if id_volta != id_alice {
            return Err(format!(
                "o occupant-id mudou entre sessões/recursos/nicks: {id_alice} → {id_volta}"
            ));
        }
        alice2.sair_sala(SALA8, "alice2").map_err(erro_agente)?;
        alice2.sair().map_err(erro_agente)?;
        let alice = e.alice.as_mut().unwrap();
        let outra = alice.entrar_sala(SALA8B, "alice").map_err(erro_agente)?;
        let id_outra = occupant_id_de(&outra)
            .ok_or_else(|| format!("a outra sala não carrega occupant-id: {outra}"))?;
        if id_outra == id_alice {
            return Err("o occupant-id se repetiu noutra sala".to_string());
        }
        Ok("occupant-id igual na presença e na reflexão, estável entre sessões/recursos/nicks, distinto por sala e por ocupante, opaco".to_string())
    });

    if let Some(a) = r.estado.alice.as_mut() {
        let _ = a.sair();
    }
    if let Some(b) = r.estado.bob.as_mut() {
        let _ = b.sair();
    }
    let logs = r.estado.d.coletar_logs().unwrap_or_default();
    let prova = r.estado.d.desmontar();
    fechar(r, sut, logs, prova)
}
