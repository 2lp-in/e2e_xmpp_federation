//! As trilhas c2s da coreografia: os roteiros C1–C8
//! contra Prosody e Burburinho descartáveis. Cada
//! roteiro é a tradução fiel da rodada que vivia no
//! teste do driver (mesmas adaptações medidas contra o
//! servidor real — presença antes do roster no Prosody,
//! tentativas registradas no Burburinho), devolvendo
//! uma célula por função em vez de pânico por asserção.

use super::{Celula, MAX_TENTATIVAS, Resultado, Roteiro, TrilhaResultado, Via, com_repeticao};
use crate::agente::{Agente, ConfigConexao, ErroAgente};
use crate::burburinho::BurburinhoDriver;
use crate::driver::{Capacidades, CenarioCertificado, Driver, Pedido};
use crate::ejabberd::EjabberdDriver;
use crate::openfire::OpenfireDriver;
use crate::prosody::ProsodyDriver;
use std::time::Duration;

const SENHA: &str = "senha-de-bancada";
const DOMINIO: &str = "alfa.test";

fn pedido(direct_tls: bool) -> Pedido {
    Pedido {
        dominio: DOMINIO.to_string(),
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

fn cfg(
    porta: u16,
    ca_der: Vec<u8>,
    usuario: &str,
    recurso: &str,
    sm: bool,
    segundos: u64,
) -> ConfigConexao {
    ConfigConexao {
        host: "127.0.0.1".to_string(),
        porta,
        dominio: DOMINIO.to_string(),
        usuario: usuario.to_string(),
        senha: SENHA.to_string(),
        recurso: recurso.to_string(),
        ca_der,
        sm,
        timeout: Duration::from_secs(segundos),
    }
}

fn erro_agente(e: ErroAgente) -> String {
    format!("{e:?}")
}

/// O predicado da régua pros passos do agente: só o
/// prazo nomeado da espera repete — qualquer outro
/// erro do agente encerra o passo na hora.
fn eh_prazo_do_agente(erro: &ErroAgente) -> bool {
    erro.codigo() == "ERR_TIMEOUT_PASSO"
}

/// O corpo da mensagem offline do C5 na tentativa `n`:
/// a primeira usa o corpo canônico da trilha; as
/// seguintes levam o sufixo da tentativa, pra entrega
/// de uma tentativa anterior não satisfazer a espera
/// da seguinte — a régua do #35 cobra a entrega da
/// mensagem **desta** tentativa, mandada com o Bob
/// fora e recebida na volta dele.
fn corpo_offline(base: &str, tentativa: u32) -> String {
    if tentativa == 1 {
        base.to_string()
    } else {
        format!("{base} (tentativa {tentativa})")
    }
}

/// O erro de um passo sob a régua quando as tentativas
/// acabam: o prazo final ganha o registro das
/// tentativas na evidência; qualquer outro erro passa
/// como veio, com o código e o passo dele.
fn erro_esgotado(erro: ErroAgente, tentativas: u32) -> ErroAgente {
    if erro.codigo() == "ERR_TIMEOUT_PASSO" && tentativas > 1 {
        ErroAgente::novo(
            erro.passo(),
            "ERR_TIMEOUT_PASSO",
            format!(
                "entrega offline não aconteceu em {tentativas} tentativas; última espera: {}",
                erro.evidencia()
            ),
        )
    } else {
        erro
    }
}

/// O encerramento comum dos roteiros c2s: sai das
/// sessões que existirem, desmonta e devolve o
/// resultado da trilha. Prova de desmontagem
/// incompleta vira uma célula de falha própria — a
/// desmontagem é parte do contrato da rodada.
fn encerrar<S>(
    mut r: Roteiro<S>,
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
    if let Some(f) = prova_falha {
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

// ———————————————————————————————— Prosody ————————————————————————————————

struct EstadoProsody {
    d: ProsodyDriver,
    alice: Option<Agente>,
    bob: Option<Agente>,
}

impl EstadoProsody {
    fn cfg(&self, usuario: &str, recurso: &str, sm: bool) -> ConfigConexao {
        let e = self.d.enderecos().expect("enderecos");
        cfg(
            e.c2s_starttls.expect("porta c2s"),
            self.d.ca_der(),
            usuario,
            recurso,
            sm,
            10,
        )
    }
}

pub fn prosody() -> TrilhaResultado {
    let mut d = ProsodyDriver::novo();
    let setup = d
        .provisionar(&pedido(false))
        .and_then(|_| d.criar_conta("alice", SENHA))
        .and_then(|_| d.criar_conta("bob", SENHA));
    let mut r = Roteiro::novo(EstadoProsody {
        d,
        alice: None,
        bob: None,
    });
    if let Err(e) = setup {
        r.passo("C1", Via::C2s, move |_| Err(format!("setup: {e:?}")));
        // Os passos seguintes viram NaoExecutado pelo
        // motor; o encerramento desmonta o que houver.
        for f in ["C3", "C4", "C5", "C6", "C7", "C8", "C2"] {
            r.passo(f, Via::C2s, |_| Ok(String::new()));
        }
        let logs = r.estado.d.coletar_logs().unwrap_or_default();
        let prova = r.estado.d.desmontar();
        return encerrar(
            r,
            "c2s:prosody",
            "Prosody 0.12.4-1build3 (pinado)".into(),
            logs,
            prova,
        );
    }

    r.passo("C1", Via::C2s, |e| {
        let alice =
            Agente::conectar_starttls(&e.cfg("alice", "celular", false)).map_err(erro_agente)?;
        let bob =
            Agente::conectar_starttls(&e.cfg("bob", "celular", false)).map_err(erro_agente)?;
        e.alice = Some(alice);
        e.bob = Some(bob);
        Ok("login STARTTLS (SCRAM-SHA-256) das duas pontas".to_string())
    });

    r.passo("C3", Via::C2s, |e| {
        let alice = e.alice.as_mut().unwrap();
        let bob = e.bob.as_mut().unwrap();
        // Presença inicial antes do roster: é ela que
        // destrava a entrega dos pedidos de assinatura
        // no Prosody.
        alice.anunciar_presenca().map_err(erro_agente)?;
        bob.anunciar_presenca().map_err(erro_agente)?;
        alice
            .adicionar_roster("bob@alfa.test")
            .map_err(erro_agente)?;
        bob.esperar_assinatura_de("alice@alfa.test")
            .map_err(erro_agente)?;
        bob.aprovar_assinatura("alice@alfa.test")
            .map_err(erro_agente)?;
        alice
            .esperar_assinatura_de("bob@alfa.test")
            .map_err(erro_agente)?;
        alice
            .aprovar_assinatura("bob@alfa.test")
            .map_err(erro_agente)?;
        // O reanúncio é o que o Prosody entrega pro novo
        // assinante.
        alice.anunciar_presenca().map_err(erro_agente)?;
        bob.esperar_presenca("alice@alfa.test", None)
            .map_err(erro_agente)?;
        Ok("roster mútuo em both; presença entregue ao assinante".to_string())
    });

    r.passo("C4", Via::C2s, |e| {
        let alice = e.alice.as_mut().unwrap();
        let bob = e.bob.as_mut().unwrap();
        alice
            .enviar_mensagem("bob@alfa.test", "rodada prosody um")
            .map_err(erro_agente)?;
        bob.esperar_mensagem("alice@alfa.test", "rodada prosody um")
            .map_err(erro_agente)?;
        Ok("mensagem ao vivo alice → bob".to_string())
    });

    r.passo("C5", Via::C2s, |e| {
        // A régua de repetição registrada (SPEC-001,
        // ticket #35): sob contenção, o assentamento de
        // 500 ms não cobre o processamento do logout e a
        // mensagem se perde pro recurso morrendo — cada
        // tentativa refaz o passo inteiro (sair,
        // assentar, mandar o corpo da tentativa, voltar
        // e receber), e só o prazo da espera repete.
        let (ev, _) = com_repeticao(
            eh_prazo_do_agente,
            |tentativa| -> Result<String, ErroAgente> {
                let mut bob = e.bob.take().ok_or_else(|| {
                    ErroAgente::novo("C5", "ERR_CONEXAO", "bob ausente no estado")
                })?;
                bob.sair()?;
                // O servidor precisa processar o logout
                // antes da mensagem cair na fila offline
                // (corrida real, provada em rodada).
                std::thread::sleep(Duration::from_millis(500));
                let corpo = corpo_offline("guardada no prosody", tentativa);
                e.alice
                    .as_mut()
                    .ok_or_else(|| {
                        ErroAgente::novo("C5", "ERR_CONEXAO", "alice ausente no estado")
                    })?
                    .enviar_mensagem("bob@alfa.test", &corpo)?;
                let mut bob = Agente::conectar_starttls(&e.cfg("bob", "celular", false))?;
                bob.anunciar_presenca()?;
                let espera = bob.esperar_mensagem("alice@alfa.test", &corpo);
                // O bob reconectado volta pro estado em
                // qualquer desfecho: é ele que a próxima
                // tentativa faz sair, e é ele que o
                // encerramento desliga.
                e.bob = Some(bob);
                espera.map(|_| {
                    format!(
                        "bob saiu, recebeu da fila offline ao voltar (entrega na tentativa {tentativa} de {MAX_TENTATIVAS})"
                    )
                })
            },
        )
        .map_err(|(erro, tentativas)| erro_agente(erro_esgotado(erro, tentativas)))?;
        Ok(ev)
    });

    r.passo("C6", Via::C2s, |e| {
        let bob = e.bob.as_mut().unwrap();
        let arq = bob
            .consultar_arquivo("alice@alfa.test")
            .map_err(erro_agente)?;
        if arq.contagem >= 1
            && arq
                .resultados
                .iter()
                .any(|x| x.contains("rodada prosody um"))
        {
            Ok(format!(
                "MAM responde com a conversa ({} resultados)",
                arq.contagem
            ))
        } else {
            Err(format!("MAM sem a mensagem: {arq:?}"))
        }
    });

    r.passo("C7", Via::C2s, |e| {
        let mut alice2 =
            Agente::conectar_starttls(&e.cfg("alice", "tablet", false)).map_err(erro_agente)?;
        alice2.ligar_carbons().map_err(erro_agente)?;
        // O Prosody só carbon-copia pros recursos fora
        // da prioridade máxima.
        alice2
            .anunciar_presenca_prioridade(-1)
            .map_err(erro_agente)?;
        let bob = e.bob.as_mut().unwrap();
        bob.enviar_mensagem("alice@alfa.test", "copia pra familia")
            .map_err(erro_agente)?;
        alice2
            .esperar_carbon("copia pra familia")
            .map_err(erro_agente)?;
        alice2.sair().map_err(erro_agente)?;
        Ok("cópia received no segundo recurso (prioridade −1)".to_string())
    });

    r.passo("C8", Via::C2s, |e| {
        let mut sm = Agente::conectar_starttls(&e.cfg("alice", "sm", true)).map_err(erro_agente)?;
        let previd = sm.previd().expect("previd").to_string();
        let bob = e.bob.as_mut().unwrap();
        bob.enviar_mensagem("alice@alfa.test/sm", "sobrevive a queda")
            .map_err(erro_agente)?;
        sm.esperar_mensagem("bob@alfa.test", "sobrevive a queda")
            .map_err(erro_agente)?;
        sm.confirmar_ate(1).map_err(erro_agente)?;
        sm.derrubar_sem_adeus();
        // O servidor precisa notar a queda pra hibernar.
        std::thread::sleep(Duration::from_millis(600));
        let retomada =
            Agente::retomar(&e.cfg("alice", "sm", true), &previd, 1).map_err(erro_agente)?;
        if retomada.stanzas_reenviadas().is_empty() {
            Ok("retomada com h=1: nada reenviado, como confirmado".to_string())
        } else {
            Err(format!(
                "reenviou o que estava confirmado: {:?}",
                retomada.stanzas_reenviadas()
            ))
        }
    });

    r.passo("C2", Via::C2s, |e| {
        let end = e.d.enderecos().map_err(|err| format!("{err:?}"))?;
        let mut c = e.cfg("alice", "direto", false);
        c.porta = end.c2s_direct_tls.ok_or("sem porta de TLS direto")?;
        let mut direta = Agente::conectar_tls_direto(&c).map_err(erro_agente)?;
        direta.sair().map_err(erro_agente)?;
        Ok("login por Direct TLS (legacy_ssl)".to_string())
    });

    if let Some(a) = r.estado.alice.as_mut() {
        let _ = a.sair();
    }
    if let Some(b) = r.estado.bob.as_mut() {
        let _ = b.sair();
    }
    let logs = r.estado.d.coletar_logs().unwrap_or_default();
    let prova = r.estado.d.desmontar();
    encerrar(
        r,
        "c2s:prosody",
        "Prosody 0.12.4-1build3 (pinado)".into(),
        logs,
        prova,
    )
}

// ———————————————————————————————— Burburinho ————————————————————————————————

struct EstadoBurburinho {
    d: BurburinhoDriver,
    alice: Option<Agente>,
    bob: Option<Agente>,
    tentativas_c1: String,
    tentativas_c8: u32,
}

impl EstadoBurburinho {
    fn cfg(&self, usuario: &str, recurso: &str, sm: bool, segundos: u64) -> ConfigConexao {
        let e = self.d.enderecos().expect("enderecos");
        cfg(
            e.c2s_starttls.expect("porta c2s"),
            self.d.ca_der(),
            usuario,
            recurso,
            sm,
            segundos,
        )
    }

    /// A conexão STARTTLS com a régua do burburinho#65:
    /// repete só a falha de handshake (EOF de subida),
    /// e devolve o número de tentativas pra evidência.
    fn conectar(
        &self,
        usuario: &str,
        recurso: &str,
        sm: bool,
        segundos: u64,
    ) -> Result<(Agente, u32), String> {
        let mut tentativas = 0;
        loop {
            tentativas += 1;
            match Agente::conectar_starttls(&self.cfg(usuario, recurso, sm, segundos)) {
                Ok(a) => return Ok((a, tentativas)),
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

    fn retomar(&self, previd: &str, h: u64) -> Result<(Agente, u32), String> {
        let mut tentativas = 0;
        loop {
            tentativas += 1;
            match Agente::retomar(&self.cfg("alice", "sm", true, 10), previd, h) {
                Ok(a) => return Ok((a, tentativas)),
                Err(e) if tentativas < 5 && format!("{e}").contains("handshake TLS falhou") => {
                    continue;
                }
                Err(e) => {
                    return Err(format!("retomar alice/sm (tentativa {tentativas}): {e}"));
                }
            }
        }
    }
}

pub fn burburinho() -> TrilhaResultado {
    let mut d = BurburinhoDriver::novo();
    let setup = d
        .provisionar(&pedido(true))
        .and_then(|_| d.criar_conta("alice", SENHA))
        .and_then(|_| d.criar_conta("bob", SENHA))
        .and_then(|_| d.criar_conta("carol", SENHA));
    let commit = d
        .commit_sob_teste()
        .map(|c| c.to_string())
        .unwrap_or_else(|| "desconhecido".to_string());
    let sut = format!("Burburinho (commit {commit})");
    let mut r = Roteiro::novo(EstadoBurburinho {
        d,
        alice: None,
        bob: None,
        tentativas_c1: String::new(),
        tentativas_c8: 0,
    });
    if let Err(e) = setup {
        r.passo("C1", Via::C2s, move |_| Err(format!("setup: {e:?}")));
        for f in ["C3", "C4", "C5", "C6", "C7", "C8", "C2"] {
            r.passo(f, Via::C2s, |_| Ok(String::new()));
        }
        let logs = r.estado.d.coletar_logs().unwrap_or_default();
        let prova = r.estado.d.desmontar();
        return encerrar(r, "c2s:burburinho", sut, logs, prova);
    }

    r.passo("C1", Via::C2s, |e| {
        let (alice, ta) = e.conectar("alice", "celular", false, 10)?;
        let (bob, tb) = e.conectar("bob", "celular", false, 10)?;
        e.tentativas_c1 = format!(
            "alice={ta} tentativa(s), bob={tb} tentativa(s) — tentativas à mostra pela corrida do burburinho#65"
        );
        e.alice = Some(alice);
        e.bob = Some(bob);
        Ok(e.tentativas_c1.clone())
    });

    r.passo("C3", Via::C2s, |e| {
        {
            let alice = e.alice.as_mut().unwrap();
            let bob = e.bob.as_mut().unwrap();
            alice.anunciar_presenca().map_err(erro_agente)?;
            bob.anunciar_presenca().map_err(erro_agente)?;
            alice
                .adicionar_roster("bob@alfa.test")
                .map_err(erro_agente)?;
            bob.esperar_assinatura_de("alice@alfa.test")
                .map_err(erro_agente)?;
            bob.aprovar_assinatura("alice@alfa.test")
                .map_err(erro_agente)?;
            alice
                .esperar_assinatura_de("bob@alfa.test")
                .map_err(erro_agente)?;
            alice
                .aprovar_assinatura("bob@alfa.test")
                .map_err(erro_agente)?;
            alice.anunciar_presenca().map_err(erro_agente)?;
            bob.esperar_presenca("alice@alfa.test", None)
                .map_err(erro_agente)?;
        }
        // Segunda metade: presença não vaza pra quem não
        // assina (a carol espera no prazo curto e não
        // recebe nada).
        let (mut carol, _) = e.conectar("carol", "celular", false, 3)?;
        carol.anunciar_presenca().map_err(erro_agente)?;
        e.alice
            .as_mut()
            .unwrap()
            .anunciar_presenca()
            .map_err(erro_agente)?;
        if carol.esperar_presenca("alice@alfa.test", None).is_ok() {
            return Err("presença da alice vazou pra carol, que não assina".to_string());
        }
        carol.sair().map_err(erro_agente)?;
        Ok("roster mútuo em both; presença não vaza pra não-assinante".to_string())
    });

    r.passo("C4", Via::C2s, |e| {
        let alice = e.alice.as_mut().unwrap();
        let bob = e.bob.as_mut().unwrap();
        alice
            .enviar_mensagem("bob@alfa.test", "rodada burburinho um")
            .map_err(erro_agente)?;
        bob.esperar_mensagem("alice@alfa.test", "rodada burburinho um")
            .map_err(erro_agente)?;
        bob.enviar_mensagem("alice@alfa.test", "resposta da rodada um")
            .map_err(erro_agente)?;
        alice
            .esperar_mensagem("bob@alfa.test", "resposta da rodada um")
            .map_err(erro_agente)?;
        Ok("mensagem ida e volta ao vivo".to_string())
    });

    r.passo("C5", Via::C2s, |e| {
        // A régua de repetição registrada (SPEC-001,
        // ticket #35): sob contenção, o assentamento de
        // 500 ms não cobre o processamento do logout e a
        // mensagem se perde pro recurso morrendo — cada
        // tentativa refaz o passo inteiro (sair,
        // assentar, mandar o corpo da tentativa, voltar
        // e receber), e só o prazo da espera repete.
        let (ev, _) = com_repeticao(
            eh_prazo_do_agente,
            |tentativa| -> Result<String, ErroAgente> {
                let mut bob = e.bob.take().ok_or_else(|| {
                    ErroAgente::novo("C5", "ERR_CONEXAO", "bob ausente no estado")
                })?;
                bob.sair()?;
                // O servidor precisa processar o logout
                // antes da mensagem cair na fila offline
                // (corrida real, provada em rodada).
                // Nota: sincronizar pela presença
                // unavailable do bob foi tentado e mediu
                // PIOR neste servidor (a entrega offline
                // passou a falhar sempre) — fica o prazo
                // dentro de cada tentativa, e as
                // tentativas registradas aqui.
                std::thread::sleep(Duration::from_millis(500));
                let corpo = corpo_offline("guardada no burburinho", tentativa);
                e.alice
                    .as_mut()
                    .ok_or_else(|| {
                        ErroAgente::novo("C5", "ERR_CONEXAO", "alice ausente no estado")
                    })?
                    .enviar_mensagem("bob@alfa.test", &corpo)?;
                let (mut bob, _) = e
                    .conectar("bob", "celular", false, 10)
                    .map_err(|s| ErroAgente::novo("C5", "ERR_CONEXAO", s))?;
                bob.anunciar_presenca()?;
                let espera = bob.esperar_mensagem("alice@alfa.test", &corpo);
                // O bob reconectado volta pro estado em
                // qualquer desfecho: é ele que a próxima
                // tentativa faz sair, e é ele que o
                // encerramento desliga.
                e.bob = Some(bob);
                espera.map(|_| {
                    format!(
                        "bob saiu, recebeu da fila offline ao voltar (entrega na tentativa {tentativa} de {MAX_TENTATIVAS})"
                    )
                })
            },
        )
        .map_err(|(erro, tentativas)| erro_agente(erro_esgotado(erro, tentativas)))?;
        Ok(ev)
    });

    r.passo("C6", Via::C2s, |e| {
        let bob = e.bob.as_mut().unwrap();
        let arq = bob
            .consultar_arquivo("alice@alfa.test")
            .map_err(erro_agente)?;
        if arq.contagem >= 1
            && arq
                .resultados
                .iter()
                .any(|x| x.contains("rodada burburinho um"))
        {
            Ok(format!(
                "MAM responde com a conversa ({} resultados)",
                arq.contagem
            ))
        } else {
            Err(format!("MAM sem a mensagem: {arq:?}"))
        }
    });

    // C7 com a guarda da sucessão do burburinho#68
    // (ticket #37): o passo mede a forma que chegar no
    // recurso de prioridade −1. A forma corrigida —
    // original no recurso principal, cópia `received`
    // no tablet — é `passa`; a forma antiga — original
    // no tablet — segue nomeada como a divergência.
    // A cópia `sent` é cobrada nas duas formas.
    r.passo_com_resultado("C7", Via::C2s, |e| {
        let (mut alice2, _) = e.conectar("alice", "tablet", false, 10)?;
        alice2.ligar_carbons().map_err(erro_agente)?;
        alice2
            .anunciar_presenca_prioridade(-1)
            .map_err(erro_agente)?;
        // Sincronização da corrida medida no #37: um
        // iq na PRÓPRIA sessão do tablet faz barreira
        // — as stanzas de uma sessão são processadas
        // em ordem, e a resposta prova que a presença
        // de prioridade −1 pousou antes de o bob
        // mandar. Sem isso, a mensagem pode ser
        // roteada antes e a forma medida vira a antiga
        // sem divergência no SUT.
        alice2
            .consultar_disco_dominio(DOMINIO)
            .map_err(erro_agente)?;
        let bob = e.bob.as_mut().unwrap();
        bob.enviar_mensagem("alice@alfa.test", "copia pra familia")
            .map_err(erro_agente)?;
        // O original tem que pousar no recurso
        // principal — nas duas formas ele pousa; se
        // não pousar, é falha nova, não a divergência.
        let alice = e.alice.as_mut().unwrap();
        alice
            .esperar_mensagem("bob@alfa.test", "copia pra familia")
            .map_err(erro_agente)?;
        // A classificação da entrega no tablet é a
        // medição do passo.
        let forma = alice2
            .esperar_entrega_bare("copia pra familia")
            .map_err(erro_agente)?;
        // A cópia `sent` funciona e segue cobrada.
        let alice = e.alice.as_mut().unwrap();
        alice
            .enviar_mensagem("bob@alfa.test", "saindo com copia")
            .map_err(erro_agente)?;
        alice2
            .esperar_carbon("saindo com copia")
            .map_err(erro_agente)?;
        alice2.sair().map_err(erro_agente)?;
        match forma {
            crate::agente::EntregaBare::CarbonRecebido(_) => Ok((
                Resultado::Passa,
                "original no principal, cópia received no tablet, cópia sent ok".to_string(),
            )),
            crate::agente::EntregaBare::Original(_) => Ok((
                Resultado::Divergencia {
                    ticket: "burburinho#68",
                    detalhe: "C7-chegada: original entregue ao recurso de prioridade −1, sem cópia received (contra RFC 6121 §8.5.2.1.1 e a coreografia C7); a cópia sent chega".to_string(),
                },
                "sent ok; chegada na forma divergente do burburinho#68".to_string(),
            )),
        }
    });

    r.passo("C8", Via::C2s, |e| {
        let (mut sm, _) = e.conectar("alice", "sm", true, 10)?;
        let previd = sm.previd().expect("previd").to_string();
        let bob = e.bob.as_mut().unwrap();
        bob.enviar_mensagem("alice@alfa.test/sm", "primeira da queda")
            .map_err(erro_agente)?;
        sm.esperar_mensagem("bob@alfa.test", "primeira da queda")
            .map_err(erro_agente)?;
        bob.enviar_mensagem("alice@alfa.test/sm", "segunda da queda")
            .map_err(erro_agente)?;
        // Recebe a segunda de verdade antes de confirmar
        // só a primeira (a corrida medida no #9).
        sm.esperar_mensagem("bob@alfa.test", "segunda da queda")
            .map_err(erro_agente)?;
        sm.confirmar_ate(1).map_err(erro_agente)?;
        sm.derrubar_sem_adeus();
        std::thread::sleep(Duration::from_millis(600));
        let (retomada, tentativas) = e.retomar(&previd, 1)?;
        e.tentativas_c8 = tentativas;
        let reenviadas = retomada.stanzas_reenviadas();
        if reenviadas.iter().any(|s| s.contains("segunda da queda"))
            && !reenviadas.iter().any(|s| s.contains("primeira da queda"))
        {
            Ok(format!(
                "retomada reenvia só a não confirmada (retomada em {tentativas} tentativa(s))"
            ))
        } else {
            Err(format!("reenviadas erradas: {reenviadas:?}"))
        }
    });

    r.passo("C2", Via::C2s, |e| {
        let end = e.d.enderecos().map_err(|err| format!("{err:?}"))?;
        let mut c = e.cfg("alice", "direto", false, 10);
        c.porta = end.c2s_direct_tls.ok_or("sem porta de TLS direto")?;
        let mut direta = Agente::conectar_tls_direto(&c).map_err(erro_agente)?;
        direta.sair().map_err(erro_agente)?;
        Ok("login por Direct TLS".to_string())
    });

    if let Some(a) = r.estado.alice.as_mut() {
        let _ = a.sair();
    }
    if let Some(b) = r.estado.bob.as_mut() {
        let _ = b.sair();
    }
    let logs = r.estado.d.coletar_logs().unwrap_or_default();
    let prova = r.estado.d.desmontar();
    encerrar(r, "c2s:burburinho", sut, logs, prova)
}

// ———————————————————————————————— ejabberd ————————————————————————————————

struct EstadoEjabberd {
    d: EjabberdDriver,
    alice: Option<Agente>,
    bob: Option<Agente>,
}

impl EstadoEjabberd {
    fn cfg(&self, usuario: &str, recurso: &str, sm: bool) -> ConfigConexao {
        let e = self.d.enderecos().expect("enderecos");
        cfg(
            e.c2s_starttls.expect("porta c2s"),
            self.d.ca_der(),
            usuario,
            recurso,
            sm,
            10,
        )
    }
}

pub fn ejabberd() -> TrilhaResultado {
    let mut d = EjabberdDriver::novo();
    let setup = d
        .provisionar(&pedido(true))
        .and_then(|_| d.criar_conta("alice", SENHA))
        .and_then(|_| d.criar_conta("bob", SENHA));
    let mut r = Roteiro::novo(EstadoEjabberd {
        d,
        alice: None,
        bob: None,
    });
    if let Err(e) = setup {
        r.passo("C1", Via::C2s, move |_| Err(format!("setup: {e:?}")));
        // Os passos seguintes viram NaoExecutado pelo
        // motor; o encerramento desmonta o que houver.
        for f in ["C3", "C4", "C5", "C6", "C7", "C8", "C2"] {
            r.passo(f, Via::C2s, |_| Ok(String::new()));
        }
        let logs = r.estado.d.coletar_logs().unwrap_or_default();
        let prova = r.estado.d.desmontar();
        return encerrar(
            r,
            "c2s:ejabberd",
            "ejabberd 23.10-1 (pinado)".into(),
            logs,
            prova,
        );
    }

    r.passo("C1", Via::C2s, |e| {
        let alice =
            Agente::conectar_starttls(&e.cfg("alice", "celular", false)).map_err(erro_agente)?;
        let bob =
            Agente::conectar_starttls(&e.cfg("bob", "celular", false)).map_err(erro_agente)?;
        e.alice = Some(alice);
        e.bob = Some(bob);
        Ok("login STARTTLS (SCRAM) das duas pontas".to_string())
    });

    r.passo("C3", Via::C2s, |e| {
        let alice = e.alice.as_mut().unwrap();
        let bob = e.bob.as_mut().unwrap();
        alice.anunciar_presenca().map_err(erro_agente)?;
        bob.anunciar_presenca().map_err(erro_agente)?;
        alice
            .adicionar_roster("bob@alfa.test")
            .map_err(erro_agente)?;
        bob.esperar_assinatura_de("alice@alfa.test")
            .map_err(erro_agente)?;
        bob.aprovar_assinatura("alice@alfa.test")
            .map_err(erro_agente)?;
        alice
            .esperar_assinatura_de("bob@alfa.test")
            .map_err(erro_agente)?;
        alice
            .aprovar_assinatura("bob@alfa.test")
            .map_err(erro_agente)?;
        alice.anunciar_presenca().map_err(erro_agente)?;
        bob.esperar_presenca("alice@alfa.test", None)
            .map_err(erro_agente)?;
        Ok("roster mútuo em both; presença entregue ao assinante".to_string())
    });

    r.passo("C4", Via::C2s, |e| {
        let alice = e.alice.as_mut().unwrap();
        let bob = e.bob.as_mut().unwrap();
        alice
            .enviar_mensagem("bob@alfa.test", "rodada ejabberd um")
            .map_err(erro_agente)?;
        bob.esperar_mensagem("alice@alfa.test", "rodada ejabberd um")
            .map_err(erro_agente)?;
        Ok("mensagem ao vivo alice → bob".to_string())
    });

    r.passo("C5", Via::C2s, |e| {
        // A régua de repetição registrada (SPEC-001,
        // ticket #35), como nas trilhas irmãs.
        let (ev, _) = com_repeticao(
            eh_prazo_do_agente,
            |tentativa| -> Result<String, ErroAgente> {
                let mut bob = e.bob.take().ok_or_else(|| {
                    ErroAgente::novo("C5", "ERR_CONEXAO", "bob ausente no estado")
                })?;
                bob.sair()?;
                std::thread::sleep(Duration::from_millis(500));
                let corpo = corpo_offline("guardada no ejabberd", tentativa);
                e.alice
                    .as_mut()
                    .ok_or_else(|| {
                        ErroAgente::novo("C5", "ERR_CONEXAO", "alice ausente no estado")
                    })?
                    .enviar_mensagem("bob@alfa.test", &corpo)?;
                let mut bob = Agente::conectar_starttls(&e.cfg("bob", "celular", false))?;
                bob.anunciar_presenca()?;
                let espera = bob.esperar_mensagem("alice@alfa.test", &corpo);
                e.bob = Some(bob);
                espera.map(|_| {
                    format!(
                        "bob saiu, recebeu da fila offline ao voltar (entrega na tentativa {tentativa} de {MAX_TENTATIVAS})"
                    )
                })
            },
        )
        .map_err(|(erro, tentativas)| erro_agente(erro_esgotado(erro, tentativas)))?;
        Ok(ev)
    });

    r.passo("C6", Via::C2s, |e| {
        let bob = e.bob.as_mut().unwrap();
        let arq = bob
            .consultar_arquivo("alice@alfa.test")
            .map_err(erro_agente)?;
        if arq.contagem >= 1
            && arq
                .resultados
                .iter()
                .any(|x| x.contains("rodada ejabberd um"))
        {
            Ok(format!(
                "MAM responde com a conversa ({} resultados)",
                arq.contagem
            ))
        } else {
            Err(format!("MAM sem a mensagem: {arq:?}"))
        }
    });

    r.passo("C7", Via::C2s, |e| {
        let mut alice2 =
            Agente::conectar_starttls(&e.cfg("alice", "tablet", false)).map_err(erro_agente)?;
        alice2.ligar_carbons().map_err(erro_agente)?;
        alice2
            .anunciar_presenca_prioridade(-1)
            .map_err(erro_agente)?;
        let bob = e.bob.as_mut().unwrap();
        bob.enviar_mensagem("alice@alfa.test", "copia pra familia")
            .map_err(erro_agente)?;
        alice2
            .esperar_carbon("copia pra familia")
            .map_err(erro_agente)?;
        alice2.sair().map_err(erro_agente)?;
        Ok("cópia received no segundo recurso".to_string())
    });

    r.passo("C8", Via::C2s, |e| {
        let mut sm = Agente::conectar_starttls(&e.cfg("alice", "sm", true)).map_err(erro_agente)?;
        let previd = sm.previd().expect("previd").to_string();
        let bob = e.bob.as_mut().unwrap();
        bob.enviar_mensagem("alice@alfa.test/sm", "sobrevive a queda")
            .map_err(erro_agente)?;
        sm.esperar_mensagem("bob@alfa.test", "sobrevive a queda")
            .map_err(erro_agente)?;
        sm.confirmar_ate(1).map_err(erro_agente)?;
        sm.derrubar_sem_adeus();
        // O servidor precisa notar a queda pra hibernar.
        std::thread::sleep(Duration::from_millis(600));
        let retomada =
            Agente::retomar(&e.cfg("alice", "sm", true), &previd, 1).map_err(erro_agente)?;
        if retomada.stanzas_reenviadas().is_empty() {
            Ok("retomada com h=1: nada reenviado, como confirmado".to_string())
        } else {
            Err(format!(
                "reenviou o que estava confirmado: {:?}",
                retomada.stanzas_reenviadas()
            ))
        }
    });

    r.passo("C2", Via::C2s, |e| {
        let end = e.d.enderecos().map_err(|err| format!("{err:?}"))?;
        let mut c = e.cfg("alice", "direto", false);
        c.porta = end.c2s_direct_tls.ok_or("sem porta de TLS direto")?;
        let mut direta = Agente::conectar_tls_direto(&c).map_err(erro_agente)?;
        direta.sair().map_err(erro_agente)?;
        Ok("login por Direct TLS (listener tls do ejabberd_c2s)".to_string())
    });

    if let Some(a) = r.estado.alice.as_mut() {
        let _ = a.sair();
    }
    if let Some(b) = r.estado.bob.as_mut() {
        let _ = b.sair();
    }
    let logs = r.estado.d.coletar_logs().unwrap_or_default();
    let prova = r.estado.d.desmontar();
    encerrar(
        r,
        "c2s:ejabberd",
        "ejabberd 23.10-1 (pinado)".into(),
        logs,
        prova,
    )
}

// ———————————————————————————————— Openfire ————————————————————————————————

struct EstadoOpenfire {
    d: OpenfireDriver,
    alice: Option<Agente>,
    bob: Option<Agente>,
}

impl EstadoOpenfire {
    fn cfg(&self, usuario: &str, recurso: &str, sm: bool) -> ConfigConexao {
        let e = self.d.enderecos().expect("enderecos");
        cfg(
            e.c2s_starttls.expect("porta c2s"),
            self.d.ca_der(),
            usuario,
            recurso,
            sm,
            // 30 s, não os 10 s das irmãs: a JVM sob a
            // contenção desta VM estourou os 10 s duas
            // vezes na validação do ticket #8 (a prova de
            // vermelho do cccp e a rodada de estreia em
            // release, as duas com a máquina quente de
            // compilar), sempre em espera do agente —
            // a mesma família de calibração do #7.
            30,
        )
    }
}

/// O pedido da trilha do Openfire: o manifesto medido
/// do artefato pinado — MAM fora (o disco do 5.1.2 não
/// anuncia `urn:xmpp:mam:*`; ver `docs/openfire.md`),
/// o resto dentro.
fn pedido_openfire() -> Pedido {
    Pedido {
        dominio: DOMINIO.to_string(),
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
    }
}

pub fn openfire() -> TrilhaResultado {
    let mut d = OpenfireDriver::novo();
    let setup = d
        .provisionar(&pedido_openfire())
        .and_then(|_| d.criar_conta("alice", SENHA))
        .and_then(|_| d.criar_conta("bob", SENHA));
    let mut r = Roteiro::novo(EstadoOpenfire {
        d,
        alice: None,
        bob: None,
    });
    if let Err(e) = setup {
        r.passo("C1", Via::C2s, move |_| Err(format!("setup: {e:?}")));
        // Os passos seguintes viram NaoExecutado pelo
        // motor; o encerramento desmonta o que houver.
        for f in ["C3", "C4", "C5", "C6", "C7", "C8", "C2"] {
            r.passo(f, Via::C2s, |_| Ok(String::new()));
        }
        let logs = r.estado.d.coletar_logs().unwrap_or_default();
        let prova = r.estado.d.desmontar();
        return encerrar(
            r,
            "c2s:openfire",
            "Openfire 5.1.2 (pinado)".into(),
            logs,
            prova,
        );
    }

    r.passo("C1", Via::C2s, |e| {
        let alice =
            Agente::conectar_starttls(&e.cfg("alice", "celular", false)).map_err(erro_agente)?;
        let bob =
            Agente::conectar_starttls(&e.cfg("bob", "celular", false)).map_err(erro_agente)?;
        e.alice = Some(alice);
        e.bob = Some(bob);
        Ok("login STARTTLS (PLAIN sobre TLS) das duas pontas".to_string())
    });

    r.passo("C3", Via::C2s, |e| {
        let alice = e.alice.as_mut().unwrap();
        let bob = e.bob.as_mut().unwrap();
        alice.anunciar_presenca().map_err(erro_agente)?;
        bob.anunciar_presenca().map_err(erro_agente)?;
        alice
            .adicionar_roster("bob@alfa.test")
            .map_err(erro_agente)?;
        bob.esperar_assinatura_de("alice@alfa.test")
            .map_err(erro_agente)?;
        bob.aprovar_assinatura("alice@alfa.test")
            .map_err(erro_agente)?;
        alice
            .esperar_assinatura_de("bob@alfa.test")
            .map_err(erro_agente)?;
        alice
            .aprovar_assinatura("bob@alfa.test")
            .map_err(erro_agente)?;
        alice.anunciar_presenca().map_err(erro_agente)?;
        bob.esperar_presenca("alice@alfa.test", None)
            .map_err(erro_agente)?;
        Ok("roster mútuo em both; presença entregue ao assinante".to_string())
    });

    r.passo("C4", Via::C2s, |e| {
        let alice = e.alice.as_mut().unwrap();
        let bob = e.bob.as_mut().unwrap();
        alice
            .enviar_mensagem("bob@alfa.test", "rodada openfire um")
            .map_err(erro_agente)?;
        bob.esperar_mensagem("alice@alfa.test", "rodada openfire um")
            .map_err(erro_agente)?;
        Ok("mensagem ao vivo alice → bob".to_string())
    });

    r.passo("C5", Via::C2s, |e| {
        // A régua de repetição registrada (SPEC-001,
        // ticket #35), como nas trilhas irmãs.
        let (ev, _) = com_repeticao(
            eh_prazo_do_agente,
            |tentativa| -> Result<String, ErroAgente> {
                let mut bob = e.bob.take().ok_or_else(|| {
                    ErroAgente::novo("C5", "ERR_CONEXAO", "bob ausente no estado")
                })?;
                bob.sair()?;
                std::thread::sleep(Duration::from_millis(500));
                let corpo = corpo_offline("guardada no openfire", tentativa);
                e.alice
                    .as_mut()
                    .ok_or_else(|| {
                        ErroAgente::novo("C5", "ERR_CONEXAO", "alice ausente no estado")
                    })?
                    .enviar_mensagem("bob@alfa.test", &corpo)?;
                let mut bob = Agente::conectar_starttls(&e.cfg("bob", "celular", false))?;
                bob.anunciar_presenca()?;
                let espera = bob.esperar_mensagem("alice@alfa.test", &corpo);
                e.bob = Some(bob);
                espera.map(|_| {
                    format!(
                        "bob saiu, recebeu da fila offline ao voltar (entrega na tentativa {tentativa} de {MAX_TENTATIVAS})"
                    )
                })
            },
        )
        .map_err(|(erro, tentativas)| erro_agente(erro_esgotado(erro, tentativas)))?;
        Ok(ev)
    });

    // C6 (MAM) não roda: o artefato pinado não anuncia
    // MAM — a célula nasce declarada, com a evidência
    // da medição do disco (docs/openfire.md). Não é
    // falha nem divergência: é o manifesto do driver.
    r.passo_com_resultado("C6", Via::C2s, |_| {
        Ok((
            Resultado::NaoSuportado(
                "o Openfire 5.1.2 pinado não anuncia urn:xmpp:mam:* no disco#info \
                 (53 variáveis de feature medidas); MAM no Openfire é do plugin \
                 Monitoring, que o .deb oficial pinado não traz"
                    .to_string(),
            ),
            "célula declarada pelo manifesto do driver, sem execução no fio".to_string(),
        ))
    });

    // C7 com controle positivo, pelo fato medido no
    // ticket #8: o Openfire 5.1.2 gera carbons `sent` e
    // `received` — mas o `received` só quando a mensagem
    // é endereçada ao JID completo. Pra mensagem ao JID
    // bare (a forma da coreografia), a cópia não é
    // gerada: a entrega ao recurso principal acontece, o
    // carbon não. O passo prova o controle (JID completo
    // gera o carbon) e registra a divergência nomeada
    // no bare; se um dia o bare gerar, a célula vira
    // passa e esta guarda pede revisão.
    r.passo_com_resultado("C7", Via::C2s, |e| {
        let mut alice2 =
            Agente::conectar_starttls(&e.cfg("alice", "tablet", false)).map_err(erro_agente)?;
        alice2.ligar_carbons().map_err(erro_agente)?;
        alice2
            .anunciar_presenca_prioridade(-1)
            .map_err(erro_agente)?;
        let bob = e.bob.as_mut().unwrap();
        bob.enviar_mensagem("alice@alfa.test/celular", "controle positivo do carbon")
            .map_err(erro_agente)?;
        alice2
            .esperar_carbon("controle positivo do carbon")
            .map_err(erro_agente)?;
        bob.enviar_mensagem("alice@alfa.test", "copia pra familia")
            .map_err(erro_agente)?;
        let bare = alice2.esperar_carbon("copia pra familia");
        alice2.sair().map_err(erro_agente)?;
        match bare {
            Ok(_) => Ok((
                Resultado::Passa,
                "cópia received no segundo recurso (JID bare)".to_string(),
            )),
            Err(_) => Ok((
                Resultado::Divergencia {
                    ticket: "e2e_xmpp_federation#8",
                    detalhe: "o Openfire 5.1.2 não gera carbon received pra mensagem \
                              endereçada ao JID bare: o controle positivo (JID completo \
                              alice@alfa.test/celular) gerou o carbon na mesma sessão, e a \
                              entrega do original ao recurso principal aconteceu — só a \
                              cópia pro segundo recurso não existe no caminho do bare"
                        .to_string(),
                },
                "controle positivo ok; carbon do JID bare ausente no prazo do agente".to_string(),
            )),
        }
    });

    r.passo("C8", Via::C2s, |e| {
        let mut sm = Agente::conectar_starttls(&e.cfg("alice", "sm", true)).map_err(erro_agente)?;
        let previd = sm.previd().expect("previd").to_string();
        let bob = e.bob.as_mut().unwrap();
        bob.enviar_mensagem("alice@alfa.test/sm", "sobrevive a queda")
            .map_err(erro_agente)?;
        sm.esperar_mensagem("bob@alfa.test", "sobrevive a queda")
            .map_err(erro_agente)?;
        sm.confirmar_ate(1).map_err(erro_agente)?;
        sm.derrubar_sem_adeus();
        // O servidor precisa notar a queda pra hibernar.
        std::thread::sleep(Duration::from_millis(600));
        let retomada =
            Agente::retomar(&e.cfg("alice", "sm", true), &previd, 1).map_err(erro_agente)?;
        if retomada.stanzas_reenviadas().is_empty() {
            Ok("retomada com h=1: nada reenviado, como confirmado".to_string())
        } else {
            Err(format!(
                "reenviou o que estava confirmado: {:?}",
                retomada.stanzas_reenviadas()
            ))
        }
    });

    r.passo("C2", Via::C2s, |e| {
        let end = e.d.enderecos().map_err(|err| format!("{err:?}"))?;
        let mut c = e.cfg("alice", "direto", false);
        c.porta = end.c2s_direct_tls.ok_or("sem porta de TLS direto")?;
        let mut direta = Agente::conectar_tls_direto(&c).map_err(erro_agente)?;
        direta.sair().map_err(erro_agente)?;
        Ok("login por Direct TLS".to_string())
    });

    if let Some(a) = r.estado.alice.as_mut() {
        let _ = a.sair();
    }
    if let Some(b) = r.estado.bob.as_mut() {
        let _ = b.sair();
    }
    let logs = r.estado.d.coletar_logs().unwrap_or_default();
    let prova = r.estado.d.desmontar();
    encerrar(
        r,
        "c2s:openfire",
        "Openfire 5.1.2 (pinado)".into(),
        logs,
        prova,
    )
}

#[cfg(test)]
mod testes_regua_c5 {
    use super::{corpo_offline, eh_prazo_do_agente, erro_esgotado};
    use crate::agente::ErroAgente;

    #[test]
    fn o_prazo_do_agente_e_so_o_timeout_nomeado() {
        assert!(eh_prazo_do_agente(&ErroAgente::novo(
            "C5",
            "ERR_TIMEOUT_PASSO",
            "timeout"
        )));
        assert!(!eh_prazo_do_agente(&ErroAgente::novo(
            "C5",
            "ERR_CONEXAO",
            "bob ausente no estado"
        )));
        assert!(!eh_prazo_do_agente(&ErroAgente::novo("C1", "ERR_TLS", "x")));
    }

    #[test]
    fn corpo_da_primeira_tentativa_e_o_canonico() {
        assert_eq!(
            corpo_offline("guardada no burburinho", 1),
            "guardada no burburinho"
        );
        assert_eq!(
            corpo_offline("guardada no prosody", 1),
            "guardada no prosody"
        );
    }

    #[test]
    fn corpo_das_seguintes_leva_o_sufixo_da_tentativa() {
        assert_eq!(
            corpo_offline("guardada no burburinho", 2),
            "guardada no burburinho (tentativa 2)"
        );
        assert_eq!(
            corpo_offline("guardada no prosody", 5),
            "guardada no prosody (tentativa 5)"
        );
    }

    #[test]
    fn prazo_esgotado_registra_as_tentativas_e_a_ultima_espera() {
        let e = ErroAgente::novo(
            "C4",
            "ERR_TIMEOUT_PASSO",
            "nada que casasse chegou no prazo",
        );
        let f = erro_esgotado(e, 5);
        assert_eq!(f.codigo(), "ERR_TIMEOUT_PASSO");
        assert!(
            f.evidencia().contains("em 5 tentativas"),
            "{}",
            f.evidencia()
        );
        assert!(
            f.evidencia().contains("nada que casasse chegou no prazo"),
            "{}",
            f.evidencia()
        );
    }

    #[test]
    fn prazo_sem_repeticao_passa_como_veio() {
        let e = ErroAgente::novo("C4", "ERR_TIMEOUT_PASSO", "timeout");
        let f = erro_esgotado(e, 1);
        assert_eq!(f.codigo(), "ERR_TIMEOUT_PASSO");
        assert_eq!(f.evidencia(), "timeout");
    }

    #[test]
    fn erro_duro_passa_como_veio_mesmo_com_tentativas() {
        let e = ErroAgente::novo("C5", "ERR_CONEXAO", "bob ausente no estado");
        let f = erro_esgotado(e, 3);
        assert_eq!(f.codigo(), "ERR_CONEXAO");
        assert_eq!(f.evidencia(), "bob ausente no estado");
    }
}
