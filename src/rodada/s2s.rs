//! As trilhas s2s da coreografia: os roteiros contra o
//! peer roteirizado, traduzidos das rodadas dos testes
//! dos drivers. Contra o Burburinho: S1 (disco pela
//! via), S2 (EXTERNAL ida e volta), S4 (certificado
//! estilo Let's Encrypt) e S6 (dialback). Contra o
//! Prosody e o ejabberd: S2 na ida, que é o que a
//! rodada deles mede hoje.

use super::{Roteiro, TrilhaResultado, Via};
use crate::agente::{Agente, ConfigConexao};
use crate::burburinho::BurburinhoDriver;
use crate::driver::{Capacidades, CenarioCertificado, Driver, Pedido};
use crate::ejabberd::EjabberdDriver;
use crate::openfire::OpenfireDriver;
use crate::peer::{CaminhoAutenticacao, ConfigPeer, Peer, Rede, VarianteCert};
use crate::prosody::ProsodyDriver;
use std::sync::Arc;
use std::time::Duration;

const SENHA: &str = "senha-de-bancada";

fn pedido(direct_tls: bool) -> Pedido {
    Pedido {
        dominio: "alfa.test".to_string(),
        cenario: CenarioCertificado::CaBancada,
        capacidades: Capacidades {
            mam: true,
            carbons: true,
            stream_management: true,
            dialback: true,
            websocket: false,
            direct_tls,
            pep: false,
        },
    }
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

fn encerrar<S>(
    r: Roteiro<S>,
    nome: &str,
    sut: String,
    logs: Vec<crate::driver::LinhaLog>,
    prova: Result<crate::driver::ProvaDesmontagem, crate::driver::ErroDriver>,
) -> TrilhaResultado {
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
    let mut celulas = r.celulas;
    if let Some(f) = prova_falha {
        celulas.push(super::Celula::falha("desmontar", Via::Contrato, f));
    }
    TrilhaResultado {
        nome: nome.to_string(),
        sut,
        celulas,
        logs,
        disco: None,
        desmontagem,
    }
}

/// A conexão c2s da alice na trilha do Burburinho,
/// com a régua do burburinho#65 (repete só a falha de
/// handshake da subida STARTTLS).
fn conectar_alice_burburinho(d: &BurburinhoDriver) -> Result<Agente, String> {
    let end = d.enderecos().map_err(|err| format!("{err:?}"))?;
    let cfg = ConfigConexao {
        host: "127.0.0.1".to_string(),
        porta: end.c2s_starttls.expect("porta c2s"),
        dominio: "alfa.test".to_string(),
        usuario: "alice".to_string(),
        senha: SENHA.to_string(),
        recurso: "celular".to_string(),
        ca_der: d.ca_der(),
        sm: false,
        timeout: Duration::from_secs(10),
    };
    let mut tentativas = 0;
    loop {
        tentativas += 1;
        match Agente::conectar_starttls(&cfg) {
            Ok(a) => return Ok(a),
            Err(e) if tentativas < 5 && format!("{e}").contains("handshake TLS falhou") => {
                continue;
            }
            Err(e) => {
                return Err(format!("alice conecta (tentativa {tentativas}): {e:?}"));
            }
        }
    }
}

// ———————————————————————————————— Burburinho ————————————————————————————————

struct EstadoS2sBurburinho {
    d: BurburinhoDriver,
    rede: Arc<Rede>,
    alice: Option<Agente>,
    porta_s2s: u16,
}

pub fn burburinho() -> TrilhaResultado {
    let rede: Arc<Rede> = Rede::nova();
    let mut d = BurburinhoDriver::da_rede(&rede);
    let setup = d
        .provisionar(&pedido(true))
        .and_then(|_| d.criar_conta("alice", SENHA));
    let commit = d
        .commit_sob_teste()
        .map(|c| c.to_string())
        .unwrap_or_else(|| "desconhecido".to_string());
    let sut = format!("Burburinho (commit {commit}) × peer roteirizado");
    let porta_s2s = setup
        .as_ref()
        .ok()
        .and_then(|_| d.enderecos().ok())
        .and_then(|e| e.s2s_starttls)
        .unwrap_or(0);
    let mut r = Roteiro::novo(EstadoS2sBurburinho {
        d,
        rede,
        alice: None,
        porta_s2s,
    });
    if let Err(e) = setup {
        r.passo("S2", Via::S2s, move |_| Err(format!("setup: {e:?}")));
        for f in ["S1", "S4", "S6"] {
            r.passo(f, Via::S2s, |_| Ok(String::new()));
        }
        let logs = r.estado.d.coletar_logs().unwrap_or_default();
        let prova = r.estado.d.desmontar();
        return encerrar(r, "s2s:burburinho", sut, logs, prova);
    }
    // O peer aprende onde o servidor real mora: é por
    // este registro que a verificação de dialback volta
    // nele.
    {
        let end = r.estado.d.enderecos().expect("enderecos");
        r.estado.rede.registrar_servidor(
            "alfa.test",
            porta_s2s,
            end.s2s_direct_tls.expect("s2s direta"),
        );
    }

    // S2 (ida e volta) e S1 (disco) dividem a sessão do
    // peer beta: a ida abre, o disco lê, a volta responde.
    r.passo("S2", Via::S2s, |e| {
        let beta = Peer::subir(
            cfg_peer("beta.test", VarianteCert::Completo, true),
            e.rede.clone(),
        )
        .map_err(|err| format!("peer beta sobe: {err:?}"))?;
        e.d.registrar_srv(
            "beta.test",
            "beta.test",
            beta.porta_starttls(),
            beta.porta_direta(),
        );
        let sessao = beta
            .conectar_em("127.0.0.1", e.porta_s2s, "alfa.test")
            .map_err(|err| format!("conecta no burburinho: {err:?}"))?;
        if sessao.caminho() != CaminhoAutenticacao::Externo {
            return Err(format!(
                "a federação com o burburinho devia ser EXTERNAL, foi {:?}",
                sessao.caminho()
            ));
        }
        sessao
            .enviar_mensagem("alice@alfa.test", "federacao real no burburinho")
            .map_err(|err| format!("envia: {err:?}"))?;
        // A alice local recebe pela c2s.
        let mut alice = conectar_alice_burburinho(&e.d)?;
        alice
            .anunciar_presenca()
            .map_err(|err| format!("{err:?}"))?;
        alice
            .esperar_mensagem("bancada@beta.test", "federacao real no burburinho")
            .map_err(|err| format!("alice recebe da federação: {err:?}"))?;
        // S1 mora nesta sessão: o disco lido pela via.
        let disco = sessao
            .consultar_disco("alfa.test", "info")
            .map_err(|err| format!("disco pela via s2s: {err:?}"))?;
        if !(disco.contains("identity") || disco.contains("<feature")) {
            return Err(format!("disco sem identidade nem capacidades: {disco}"));
        }
        // A volta: a alice manda pra conta do peer e o
        // Burburinho abre a via sozinho.
        alice
            .enviar_mensagem("carol@beta.test", "resposta pela fronteira")
            .map_err(|err| format!("alice envia pra fora: {err:?}"))?;
        beta.esperar_mensagem_de("alfa.test", "resposta pela fronteira")
            .map_err(|err| format!("peer recebe a volta: {err:?}"))?;
        if beta.caminho_com("alfa.test") != Some(CaminhoAutenticacao::Externo) {
            return Err(format!(
                "a volta devia ter autenticado por EXTERNAL, foi {:?}",
                beta.caminho_com("alfa.test")
            ));
        }
        e.alice = Some(alice);
        Ok(
            "EXTERNAL nos dois sentidos; disco lido pela via (S1 embutido, célula própria abaixo)"
                .to_string(),
        )
    });

    // A célula do S1 é o mesmo fato medido dentro do
    // passo S2 (a sessão é uma só): se o S2 passou, o
    // disco respondeu; se o S2 parou, o S1 não executou.
    let s2_ok = r
        .celulas
        .iter()
        .find(|c| c.funcao == "S2")
        .map(|c| matches!(c.resultado, super::Resultado::Passa))
        .unwrap_or(false);
    if s2_ok {
        r.celulas.push(super::Celula::passa(
            "S1",
            Via::S2s,
            "disco#info do Burburinho lido pela via s2s, com identidade e capacidades",
        ));
    } else {
        r.celulas.push(super::Celula::nao_executada("S1", Via::S2s));
    }

    r.passo("S4", Via::S2s, |e| {
        let gama = Peer::subir(
            cfg_peer("gama.test", VarianteCert::EstiloLetsEncrypt, true),
            e.rede.clone(),
        )
        .map_err(|err| format!("peer gama sobe: {err:?}"))?;
        e.d.registrar_srv(
            "gama.test",
            "gama.test",
            gama.porta_starttls(),
            gama.porta_direta(),
        );
        let sessao = gama
            .conectar_em("127.0.0.1", e.porta_s2s, "alfa.test")
            .map_err(|err| format!("gama conecta: {err:?}"))?;
        if sessao.caminho() != CaminhoAutenticacao::Externo {
            return Err(format!(
                "certificado estilo Let's Encrypt devia federar por EXTERNAL, foi {:?}",
                sessao.caminho()
            ));
        }
        sessao
            .enviar_mensagem("alice@alfa.test", "let's encrypt no burburinho")
            .map_err(|err| format!("gama envia: {err:?}"))?;
        let alice = e.alice.as_mut().ok_or("alice não conectada")?;
        alice
            .esperar_mensagem("bancada@gama.test", "let's encrypt no burburinho")
            .map_err(|err| format!("alice recebe do gama: {err:?}"))?;
        Ok("folha só-serverAuth federa por EXTERNAL (regressão do burburinho#50)".to_string())
    });

    r.passo("S6", Via::S2s, |e| {
        let delta = Peer::subir(
            cfg_peer("delta.test", VarianteCert::NaoConfiavel, false),
            e.rede.clone(),
        )
        .map_err(|err| format!("peer delta sobe: {err:?}"))?;
        e.d.registrar_srv(
            "delta.test",
            "delta.test",
            delta.porta_starttls(),
            delta.porta_direta(),
        );
        let sessao = delta
            .conectar_em("127.0.0.1", e.porta_s2s, "alfa.test")
            .map_err(|err| format!("delta conecta: {err:?}"))?;
        if sessao.caminho() != CaminhoAutenticacao::Dialback {
            return Err(format!(
                "sem certificado confiável, o caminho devia ser dialback, foi {:?}",
                sessao.caminho()
            ));
        }
        sessao
            .enviar_mensagem("alice@alfa.test", "dialback no burburinho")
            .map_err(|err| format!("delta envia: {err:?}"))?;
        let alice = e.alice.as_mut().ok_or("alice não conectada")?;
        alice
            .esperar_mensagem("bancada@delta.test", "dialback no burburinho")
            .map_err(|err| format!("alice recebe do delta: {err:?}"))?;
        Ok(
            "par sem certificado confiável federa por dialback, com verificação no autoritativo"
                .to_string(),
        )
    });

    if let Some(a) = r.estado.alice.as_mut() {
        let _ = a.sair();
    }
    let logs = r.estado.d.coletar_logs().unwrap_or_default();
    let prova = r.estado.d.desmontar();
    encerrar(r, "s2s:burburinho", sut, logs, prova)
}

// ———————————————————————————————— Prosody ————————————————————————————————

struct EstadoS2sProsody {
    d: ProsodyDriver,
    rede: Arc<Rede>,
    porta_s2s: u16,
}

pub fn prosody() -> TrilhaResultado {
    let rede: Arc<Rede> = Rede::nova();
    let mut d = ProsodyDriver::da_rede(&rede);
    let pedido_p = pedido(false);
    let setup = d
        .provisionar(&pedido_p)
        .and_then(|_| d.criar_conta("alice", SENHA));
    let porta_s2s = setup
        .as_ref()
        .ok()
        .and_then(|_| d.enderecos().ok())
        .and_then(|e| e.s2s_starttls)
        .unwrap_or(0);
    let mut r = Roteiro::novo(EstadoS2sProsody { d, rede, porta_s2s });
    if let Err(e) = setup {
        r.passo("S2", Via::S2s, move |_| Err(format!("setup: {e:?}")));
        let logs = r.estado.d.coletar_logs().unwrap_or_default();
        let prova = r.estado.d.desmontar();
        return encerrar(
            r,
            "s2s:prosody",
            "Prosody 0.12.4-1build3 (pinado) × peer roteirizado".into(),
            logs,
            prova,
        );
    }

    r.passo("S2", Via::S2s, |e| {
        let beta = Peer::subir(
            cfg_peer("beta.test", VarianteCert::Completo, true),
            e.rede.clone(),
        )
        .map_err(|err| format!("peer beta sobe: {err:?}"))?;
        let sessao = beta
            .conectar_em("127.0.0.1", e.porta_s2s, "alfa.test")
            .map_err(|err| format!("conecta no prosody: {err:?}"))?;
        if sessao.caminho() != CaminhoAutenticacao::Externo {
            return Err(format!(
                "a federação com o prosody devia ser EXTERNAL, foi {:?}",
                sessao.caminho()
            ));
        }
        sessao
            .enviar_mensagem("alice@alfa.test", "federacao real no prosody")
            .map_err(|err| format!("envia: {err:?}"))?;
        let end = e.d.enderecos().map_err(|err| format!("{err:?}"))?;
        let mut alice = Agente::conectar_starttls(&ConfigConexao {
            host: "127.0.0.1".to_string(),
            porta: end.c2s_starttls.expect("porta c2s"),
            dominio: "alfa.test".to_string(),
            usuario: "alice".to_string(),
            senha: SENHA.to_string(),
            recurso: "celular".to_string(),
            ca_der: e.d.ca_der(),
            sm: false,
            timeout: Duration::from_secs(10),
        })
        .map_err(|err| format!("alice conecta: {err:?}"))?;
        alice
            .anunciar_presenca()
            .map_err(|err| format!("{err:?}"))?;
        alice
            .esperar_mensagem("bancada@beta.test", "federacao real no prosody")
            .map_err(|err| format!("alice recebe da federação: {err:?}"))?;
        alice.sair().map_err(|err| format!("{err:?}"))?;
        Ok("EXTERNAL na ida; mensagem do peer entregue na conta local".to_string())
    });

    let logs = r.estado.d.coletar_logs().unwrap_or_default();
    let prova = r.estado.d.desmontar();
    encerrar(
        r,
        "s2s:prosody",
        "Prosody 0.12.4-1build3 (pinado) × peer roteirizado".into(),
        logs,
        prova,
    )
}

// ———————————————————————————————— ejabberd ————————————————————————————————

struct EstadoS2sEjabberd {
    d: EjabberdDriver,
    rede: Arc<Rede>,
    porta_s2s: u16,
}

pub fn ejabberd() -> TrilhaResultado {
    let rede: Arc<Rede> = Rede::nova();
    let mut d = EjabberdDriver::da_rede(&rede);
    let pedido_e = pedido(true);
    let setup = d
        .provisionar(&pedido_e)
        .and_then(|_| d.criar_conta("alice", SENHA));
    let porta_s2s = setup
        .as_ref()
        .ok()
        .and_then(|_| d.enderecos().ok())
        .and_then(|e| e.s2s_starttls)
        .unwrap_or(0);
    let mut r = Roteiro::novo(EstadoS2sEjabberd { d, rede, porta_s2s });
    if let Err(e) = setup {
        r.passo("S2", Via::S2s, move |_| Err(format!("setup: {e:?}")));
        let logs = r.estado.d.coletar_logs().unwrap_or_default();
        let prova = r.estado.d.desmontar();
        return encerrar(
            r,
            "s2s:ejabberd",
            "ejabberd 23.10-1 (pinado) × peer roteirizado".into(),
            logs,
            prova,
        );
    }

    r.passo("S2", Via::S2s, |e| {
        let beta = Peer::subir(
            cfg_peer("beta.test", VarianteCert::Completo, true),
            e.rede.clone(),
        )
        .map_err(|err| format!("peer beta sobe: {err:?}"))?;
        let sessao = beta
            .conectar_em("127.0.0.1", e.porta_s2s, "alfa.test")
            .map_err(|err| format!("conecta no ejabberd: {err:?}"))?;
        if sessao.caminho() != CaminhoAutenticacao::Externo {
            return Err(format!(
                "a federação com o ejabberd devia ser EXTERNAL, foi {:?}",
                sessao.caminho()
            ));
        }
        sessao
            .enviar_mensagem("alice@alfa.test", "federacao real no ejabberd")
            .map_err(|err| format!("envia: {err:?}"))?;
        let end = e.d.enderecos().map_err(|err| format!("{err:?}"))?;
        let mut alice = Agente::conectar_starttls(&ConfigConexao {
            host: "127.0.0.1".to_string(),
            porta: end.c2s_starttls.expect("porta c2s"),
            dominio: "alfa.test".to_string(),
            usuario: "alice".to_string(),
            senha: SENHA.to_string(),
            recurso: "celular".to_string(),
            ca_der: e.d.ca_der(),
            sm: false,
            // 30 s, não os 10 s das cópias leves: a
            // entrega s2s→c2s do BEAM sob a contenção
            // medida na validação do ticket #7 passou
            // dos 10 s (passo C4 em ERR_TIMEOUT_PASSO
            // com a coreografia inteira até o envio
            // verde).
            timeout: Duration::from_secs(30),
        })
        .map_err(|err| format!("alice conecta: {err:?}"))?;
        alice
            .anunciar_presenca()
            .map_err(|err| format!("{err:?}"))?;
        alice
            .esperar_mensagem("bancada@beta.test", "federacao real no ejabberd")
            .map_err(|err| format!("alice recebe da federação: {err:?}"))?;
        alice.sair().map_err(|err| format!("{err:?}"))?;
        Ok("EXTERNAL na ida; mensagem do peer entregue na conta local".to_string())
    });

    let logs = r.estado.d.coletar_logs().unwrap_or_default();
    let prova = r.estado.d.desmontar();
    encerrar(
        r,
        "s2s:ejabberd",
        "ejabberd 23.10-1 (pinado) × peer roteirizado".into(),
        logs,
        prova,
    )
}

// ———————————————————————————————— Openfire ————————————————————————————————

struct EstadoS2sOpenfire {
    d: OpenfireDriver,
    rede: Arc<Rede>,
    porta_s2s: u16,
}

pub fn openfire() -> TrilhaResultado {
    let rede: Arc<Rede> = Rede::nova();
    let mut d = OpenfireDriver::da_rede(&rede);
    let pedido_o = Pedido {
        dominio: "alfa.test".to_string(),
        cenario: CenarioCertificado::CaBancada,
        capacidades: Capacidades {
            mam: false,
            carbons: true,
            stream_management: true,
            dialback: true,
            websocket: false,
            direct_tls: true,
            pep: false,
        },
    };
    let setup = d
        .provisionar(&pedido_o)
        .and_then(|_| d.criar_conta("alice", SENHA));
    let porta_s2s = setup
        .as_ref()
        .ok()
        .and_then(|_| d.enderecos().ok())
        .and_then(|e| e.s2s_starttls)
        .unwrap_or(0);
    let mut r = Roteiro::novo(EstadoS2sOpenfire { d, rede, porta_s2s });
    if let Err(e) = setup {
        r.passo("S2", Via::S2s, move |_| Err(format!("setup: {e:?}")));
        let logs = r.estado.d.coletar_logs().unwrap_or_default();
        let prova = r.estado.d.desmontar();
        return encerrar(
            r,
            "s2s:openfire",
            "Openfire 5.1.2 (pinado) × peer roteirizado".into(),
            logs,
            prova,
        );
    }

    r.passo("S2", Via::S2s, |e| {
        let beta = Peer::subir(
            cfg_peer("beta.test", VarianteCert::Completo, true),
            e.rede.clone(),
        )
        .map_err(|err| format!("peer beta sobe: {err:?}"))?;
        let sessao = beta
            .conectar_em("127.0.0.1", e.porta_s2s, "alfa.test")
            .map_err(|err| format!("conecta no openfire: {err:?}"))?;
        if sessao.caminho() != CaminhoAutenticacao::Externo {
            return Err(format!(
                "a federação com o openfire devia ser EXTERNAL, foi {:?}",
                sessao.caminho()
            ));
        }
        sessao
            .enviar_mensagem("alice@alfa.test", "federacao real no openfire")
            .map_err(|err| format!("envia: {err:?}"))?;
        let end = e.d.enderecos().map_err(|err| format!("{err:?}"))?;
        let mut alice = Agente::conectar_starttls(&ConfigConexao {
            host: "127.0.0.1".to_string(),
            porta: end.c2s_starttls.expect("porta c2s"),
            dominio: "alfa.test".to_string(),
            usuario: "alice".to_string(),
            senha: SENHA.to_string(),
            recurso: "celular".to_string(),
            ca_der: e.d.ca_der(),
            sm: false,
            timeout: Duration::from_secs(30),
        })
        .map_err(|err| format!("alice conecta: {err:?}"))?;
        alice
            .anunciar_presenca()
            .map_err(|err| format!("{err:?}"))?;
        alice
            .esperar_mensagem("bancada@beta.test", "federacao real no openfire")
            .map_err(|err| format!("alice recebe da federação: {err:?}"))?;
        alice.sair().map_err(|err| format!("{err:?}"))?;
        Ok("EXTERNAL na ida; mensagem do peer entregue na conta local".to_string())
    });

    let logs = r.estado.d.coletar_logs().unwrap_or_default();
    let prova = r.estado.d.desmontar();
    encerrar(
        r,
        "s2s:openfire",
        "Openfire 5.1.2 (pinado) × peer roteirizado".into(),
        logs,
        prova,
    )
}
