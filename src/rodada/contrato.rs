//! A trilha de contrato: os itens da suíte de contrato
//! do #5 como funções da matriz, na mesma ordem e com
//! os mesmos predicados de `crate::contrato` — mas com
//! a semântica do runner: para na primeira falha, o
//! resto vira `NaoExecutado`, e a desmontagem de
//! limpeza acontece de qualquer jeito (a prova dela
//! vai pro pacote, sem virar função aprovada).
//!
//! A régua dos drivers continua sendo a suíte de
//! `crate::contrato` (que roda inteira e reporta tudo);
//! esta trilha é a forma dela dentro de uma rodada.

use super::{Resultado, Roteiro, TrilhaResultado, Via, com_repeticao};
use crate::contrato::{
    ITEM_CAPACIDADES, ITEM_CRIAR_CONTA, ITEM_DESMONTAR, ITEM_DISCO, ITEM_ENDERECOS, ITEM_LOGS,
    ITEM_POS_DESMONTAGEM, ITEM_PROVISIONAR,
};
use crate::driver::{
    Capacidades, CenarioCertificado, Driver, ErroDriver, Pedido, ProvaDesmontagem,
};

/// O pedido padrão das trilhas de demonstração: o
/// domínio de bancada com o manifesto completo.
pub fn pedido_padrao() -> Pedido {
    Pedido {
        dominio: "alfa.test".to_string(),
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
    }
}

struct Estado {
    d: Box<dyn Driver>,
    pedido: Pedido,
    primeiro: Result<(), ErroDriver>,
    disco_info: Option<String>,
    prova: Option<ProvaDesmontagem>,
}

pub fn executar_contrato(
    nome: &str,
    mut driver: Box<dyn Driver>,
    pedido: &Pedido,
    divergencia_disco: Option<&'static str>,
    sut: &str,
) -> TrilhaResultado {
    // O provisionar de setup é a pré-condição dos
    // itens; o resultado dele é conferido no item
    // `provisionar`, como na suíte.
    let primeiro = driver.provisionar(pedido);
    let estado = Estado {
        d: driver,
        pedido: pedido.clone(),
        primeiro,
        disco_info: None,
        prova: None,
    };
    let mut r = Roteiro::novo(estado);

    r.passo(ITEM_CAPACIDADES, Via::Contrato, |e| {
        if e.d.capacidades() == &e.pedido.capacidades {
            Ok("manifesto adotado é o do pedido".to_string())
        } else {
            Err(format!(
                "capacidades do driver {:?} != pedidas {:?}",
                e.d.capacidades(),
                e.pedido.capacidades
            ))
        }
    });

    r.passo(ITEM_PROVISIONAR, Via::Contrato, |e| {
        let segundo = e.d.provisionar(&e.pedido);
        let segundo_ok = segundo
            .as_ref()
            .map(|_| false)
            .unwrap_or_else(|err| err.codigo() == "ERR_PROVISIONAMENTO");
        if e.primeiro.is_ok() && segundo_ok {
            Ok("provisionou; o segundo provisionar é ERR_PROVISIONAMENTO".to_string())
        } else {
            Err(format!("primeiro={:?} segundo={segundo:?}", e.primeiro))
        }
    });

    r.passo(ITEM_ENDERECOS, Via::Contrato, |e| {
        let end = e.d.enderecos().map_err(|err| format!("{err:?}"))?;
        let mut portas = vec![end.c2s_starttls, end.s2s_starttls];
        if e.pedido.capacidades.direct_tls {
            portas.push(end.c2s_direct_tls);
            portas.push(end.s2s_direct_tls);
        }
        let presentes = portas.iter().all(|p| p.is_some_and(|v| v != 0));
        let valores: Vec<u16> = portas.iter().flatten().copied().collect();
        let mut distintos = valores.clone();
        distintos.sort_unstable();
        distintos.dedup();
        if !end.host.is_empty() && presentes && distintos.len() == valores.len() {
            Ok(format!("enderecos={end:?}"))
        } else {
            Err(format!("enderecos inválidos: {end:?}"))
        }
    });

    r.passo(ITEM_CRIAR_CONTA, Via::Contrato, |e| {
        let c1 = e.d.criar_conta("alice", "senha-de-bancada");
        let c2 = e.d.criar_conta("alice", "senha-de-bancada");
        let dup_ok = c2
            .as_ref()
            .map(|_| false)
            .unwrap_or_else(|err| err.codigo() == "ERR_CONTA");
        if c1.is_ok() && dup_ok {
            Ok("criou; duplicar é ERR_CONTA".to_string())
        } else {
            Err(format!("criar={c1:?} duplicar={c2:?}"))
        }
    });

    // O item disco, com a divergência nomeada quando a
    // trilha é de um SUT que a tem: a guarda é a mesma
    // dos testes do driver — forma exata ou falha. A
    // consulta em si entra na régua de repetição
    // registrada (SPEC-001, ticket #35), como na suíte
    // de contrato: só o erro de leitura Timeout repete,
    // e a classificação da divergência roda sobre a
    // resposta que vier, de qualquer tentativa.
    r.passo_com_resultado(ITEM_DISCO, Via::Contrato, |e| {
        let disco = com_repeticao(
            |err: &ErroDriver| err.codigo() == "ERR_DISCO" && format!("{err}").contains("Timeout"),
            |_| e.d.ler_disco(),
        );
        match disco {
            Ok((a, _)) => {
                e.disco_info = Some(a.info.clone());
                if a.info.contains(&e.pedido.dominio) {
                    match divergencia_disco {
                        Some(ticket) => Err(format!(
                            "a divergência {ticket} não é mais esta: o anúncio contém o domínio"
                        )),
                        None => Ok((Resultado::Passa, format!("info={}", a.info))),
                    }
                } else {
                    match divergencia_disco {
                        Some(ticket) => {
                            if a.info.contains("identity") {
                                Ok((
                                    Resultado::Divergencia {
                                        ticket,
                                        detalhe: format!(
                                            "resultado de disco sem o domínio: info={}",
                                            a.info
                                        ),
                                    },
                                    format!("info={}", a.info),
                                ))
                            } else {
                                Err(format!(
                                    "a reprovação do disco mudou de forma — a divergência {ticket} não é mais esta: info={}",
                                    a.info
                                ))
                            }
                        }
                        None => Err(format!(
                            "o anúncio cru não contém o domínio {}: info={}",
                            e.pedido.dominio, a.info
                        )),
                    }
                }
            }
            Err((err, tentativas)) => {
                if tentativas > 1 {
                    Err(format!(
                        "disco falhou após {tentativas} tentativas: {err:?}"
                    ))
                } else {
                    Err(format!("disco falhou: {err:?}"))
                }
            }
        }
    });

    r.passo(ITEM_LOGS, Via::Contrato, |e| {
        let l = e.d.coletar_logs().map_err(|err| format!("{err:?}"))?;
        let ordenado = l.windows(2).all(|w| w[0].instante < w[1].instante);
        if !l.is_empty() && ordenado {
            Ok(format!("{} linhas, em ordem de instante", l.len()))
        } else {
            Err(format!("logs inválidos: {} linhas", l.len()))
        }
    });

    r.passo(ITEM_DESMONTAR, Via::Contrato, |e| {
        let prova = e.d.desmontar().map_err(|err| format!("{err:?}"))?;
        e.prova = Some(prova);
        let end_err = e.d.enderecos().is_err();
        let conta_err = e.d.criar_conta("mallory", "senha-de-bancada").is_err();
        if prova.completa() && end_err && conta_err {
            Ok(format!(
                "prova={prova:?} enderecos_pos={end_err} conta_pos={conta_err}"
            ))
        } else {
            Err(format!(
                "prova={prova:?} enderecos_pos={end_err} conta_pos={conta_err}"
            ))
        }
    });

    r.passo(ITEM_POS_DESMONTAGEM, Via::Contrato, |e| {
        let l = e.d.coletar_logs().map_err(|err| format!("{err:?}"))?;
        if !l.is_empty() {
            Ok(format!("{} linhas após desmontar", l.len()))
        } else {
            Err("sem logs após desmontar".to_string())
        }
    });

    let mut estado = r.estado;
    // Desmontagem de limpeza: se o roteiro parou antes
    // do item desmontar, desmonta mesmo assim — a prova
    // vai pro resultado sem aprovar função nenhuma.
    if estado.prova.is_none()
        && let Ok(prova) = estado.d.desmontar()
    {
        estado.prova = Some(prova);
    }
    let logs = estado.d.coletar_logs().unwrap_or_default();
    TrilhaResultado {
        nome: nome.to_string(),
        sut: sut.to_string(),
        celulas: r.celulas,
        logs,
        disco: estado.disco_info,
        desmontagem: estado.prova.map(|p| format!("{p:?}")),
    }
}
