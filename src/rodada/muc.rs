//! A trilha MUC (ticket #27): as linhas MUC1–MUC8
//! contra o Burburinho descartável. MUC1–MUC3 medem
//! no fio o que o degrau 4 já entregou (burburinho#72,
//! #73 e #74); MUC4–MUC8 estreiam `aguardando SUT`
//! com o gate nomeado por ticket. O desenho mora em
//! `docs/muc.md`.

use super::{Celula, Resultado, Roteiro, TrilhaResultado, Via};
use crate::agente::{Agente, ConfigConexao, ErroAgente};
use crate::burburinho::BurburinhoDriver;
use crate::driver::{Capacidades, CenarioCertificado, Driver, Pedido};
use std::time::Duration;

const SENHA: &str = "senha-de-bancada";
const DOMINIO: &str = "alfa.test";
const SERVICO: &str = "conference.alfa.test";
const SALA1: &str = "sala-um@conference.alfa.test";
const SALA2: &str = "sala-dois@conference.alfa.test";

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

/// As células que aguardam o degrau: MUC4–MUC8, cada
/// uma com o gate nomeado no ticket de origem.
fn aguardando() -> Vec<Celula> {
    [
        ("MUC4", "burburinho#75 (mensagem de grupo)"),
        ("MUC5", "burburinho#76 (moderação)"),
        ("MUC6", "burburinho#77 (convites)"),
        ("MUC7", "burburinho#78 (MAM de sala)"),
        ("MUC8", "burburinho#79 (identidade estável)"),
    ]
    .into_iter()
    .map(|(funcao, gate)| Celula {
        funcao,
        via: Via::C2s,
        resultado: Resultado::AguardandoSut(format!(
            "aguarda {gate} fechar no Burburinho; a medição nasce em ticket próprio quando o degrau pousar"
        )),
        evidencia: String::new(),
    })
    .collect()
}

fn fechar(
    mut r: Roteiro<EstadoMuc>,
    sut: String,
    logs: Vec<crate::driver::LinhaLog>,
    prova: Result<crate::driver::ProvaDesmontagem, crate::driver::ErroDriver>,
) -> TrilhaResultado {
    r.celulas.extend(aguardando());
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
/// com o degrau 4 entregue até a persistência
/// (burburinho#72, #73 e #74 mergeados; o fecho do #74
/// é o PR #86). O pino global do driver é anterior ao
/// degrau — lá as salas nem existem — então a trilha
/// usa a sobreposição que o próprio driver oferece
/// (`E2E_BURBURINHO_COMMIT`), sem tocar no pino das
/// outras trilhas: cada trilha mede a versão que o
/// seu placar declara.
const COMMIT_DEGRAU4: &str = "c2f3d0232e99f8065e65234070aaddaf0655a98a";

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
        for f in ["MUC2", "MUC3"] {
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
