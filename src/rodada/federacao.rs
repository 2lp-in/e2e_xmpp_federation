//! As trilhas de federação SUT×SUT da rodada
//! inaugural (#11): Burburinho (beta.test) × Prosody
//! (alfa.test) federando de verdade, sem peer no meio.
//! O desenho mora em `docs/rodada-inaugural.md`: DNS
//! de bancada compartilhado (uma tabela, um
//! respondedor, os dois drivers registrando os
//! próprios SRV) e âncora única (os dois `da_rede`
//! sobre a mesma `Rede` da rodada).

use super::{Celula, Roteiro, TrilhaResultado, Via};
use crate::agente::{Agente, ConfigConexao};
use crate::burburinho::BurburinhoDriver;
use crate::dns::{DnsBancada, TabelaDns};
use crate::driver::{Capacidades, CenarioCertificado, Driver, Pedido, ProvaDesmontagem};
use crate::peer::Rede;
use crate::prosody::ProsodyDriver;
use std::sync::Arc;
use std::time::Duration;

const SENHA: &str = "senha-de-bancada";
const ALFA: &str = "alfa.test";
const BETA: &str = "beta.test";

fn pedido(dominio: &str, cenario: CenarioCertificado, direct_tls: bool) -> Pedido {
    Pedido {
        dominio: dominio.to_string(),
        cenario,
        capacidades: Capacidades {
            mam: true,
            carbons: true,
            stream_management: true,
            dialback: true,
            websocket: false,
            direct_tls,
        },
    }
}

/// O par da rodada: os dois drivers sobre a mesma
/// âncora e a mesma tabela, o respondedor da rodada e
/// os agentes dos dois lados.
struct Par {
    prosody: ProsodyDriver,
    burb: BurburinhoDriver,
    dns: DnsBancada,
    alice: Option<Agente>,
    carol: Option<Agente>,
    commit_burburinho: String,
}

fn cfg_agente(
    porta: u16,
    ca_der: Vec<u8>,
    dominio: &str,
    usuario: &str,
    recurso: &str,
    segundos: u64,
) -> ConfigConexao {
    ConfigConexao {
        host: "127.0.0.1".to_string(),
        porta,
        dominio: dominio.to_string(),
        usuario: usuario.to_string(),
        senha: SENHA.to_string(),
        recurso: recurso.to_string(),
        ca_der,
        sm: false,
        timeout: Duration::from_secs(segundos),
    }
}

/// O laço da régua do burburinho#65 sobre uma função
/// de conexão qualquer: repete só a falha de
/// handshake da subida STARTTLS, no máximo 5
/// tentativas; erro de outra natureza aborta na
/// hora. Genérico pra entrar com roteiro nos testes
/// (família (c) do #30) — o comportamento é o que
/// `conectar_burburinho` sempre teve.
fn conectar_com_repeticao<T, E: std::fmt::Display + std::fmt::Debug>(
    cfg: &ConfigConexao,
    mut conectar: impl FnMut(&ConfigConexao) -> Result<T, E>,
) -> Result<T, String> {
    let mut tentativas = 0;
    loop {
        tentativas += 1;
        match conectar(cfg) {
            Ok(a) => return Ok(a),
            Err(e) if tentativas < 5 && format!("{e}").contains("handshake TLS falhou") => {
                continue;
            }
            Err(e) => {
                return Err(format!(
                    "conectar {} (tentativa {tentativas}): {e:?}",
                    cfg.usuario
                ));
            }
        }
    }
}

/// A conexão com a régua do burburinho#65: repete só a
/// falha de handshake da subida STARTTLS.
fn conectar_burburinho(cfg: &ConfigConexao) -> Result<Agente, String> {
    conectar_com_repeticao(cfg, Agente::conectar_starttls)
}

fn subir_par(cenario: CenarioCertificado) -> Result<Par, String> {
    let rede: Arc<Rede> = Rede::nova();
    let tabela = TabelaDns::nova();
    let dns = DnsBancada::iniciar(&tabela).map_err(|e| format!("dns da rodada: {e:?}"))?;
    let mut prosody = ProsodyDriver::da_rede_com_dns(&rede, tabela.clone(), BETA);
    let mut burb = BurburinhoDriver::da_rede_com_dns(&rede, tabela);
    // O Burburinho provisiona PRIMEIRO: é do SRV dele
    // na tabela que a config de DNS do Prosody nasce
    // (o `local-data` do libunbound dele).
    let r = burb
        .provisionar(&pedido(BETA, cenario, true))
        .and_then(|_| prosody.provisionar(&pedido(ALFA, cenario, false)))
        .and_then(|_| prosody.criar_conta("alice", SENHA))
        .and_then(|_| burb.criar_conta("carol", SENHA));
    if let Err(e) = r {
        let _ = prosody.desmontar();
        let _ = burb.desmontar();
        return Err(format!("subir o par: {e:?}"));
    }
    let commit_burburinho = burb
        .commit_sob_teste()
        .map(|c| c.to_string())
        .unwrap_or_else(|| "desconhecido".to_string());
    let ca = rede.ca_der();
    let end_p = prosody.enderecos().map_err(|e| format!("{e:?}"))?;
    let end_b = burb.enderecos().map_err(|e| format!("{e:?}"))?;
    let alice = Agente::conectar_starttls(&cfg_agente(
        end_p.c2s_starttls.ok_or("prosody sem c2s")?,
        ca.clone(),
        ALFA,
        "alice",
        "celular",
        10,
    ))
    .map_err(|e| format!("alice conecta: {e:?}"))?;
    let carol = conectar_burburinho(&cfg_agente(
        end_b.c2s_starttls.ok_or("burburinho sem c2s")?,
        ca,
        BETA,
        "carol",
        "celular",
        10,
    ))?;
    // Presença inicial dos dois lados, como cliente de
    // verdade: sem ela, o Burburinho não trata a sessão
    // como recurso disponível pra entrega de mensagem
    // de JID bare (medido na rodada: o S1 passava e a
    // mensagem do S2 não chegava).
    let mut alice = alice;
    let mut carol = carol;
    alice
        .anunciar_presenca()
        .map_err(|e| format!("alice anuncia: {e:?}"))?;
    carol
        .anunciar_presenca()
        .map_err(|e| format!("carol anuncia: {e:?}"))?;
    Ok(Par {
        prosody,
        burb,
        dns,
        alice: Some(alice),
        carol: Some(carol),
        commit_burburinho,
    })
}

/// A linha de log nomeia o caminho de autenticação
/// s2s? Um termo basta (família (d) do #30).
fn linha_de_caminho(texto: &str) -> bool {
    let t = texto.to_lowercase();
    t.contains("external") || t.contains("authenticated")
}

/// As duas provas de desmontagem completas? A
/// desmontagem da rodada só está provada com as duas
/// (família (d) do #30).
fn provas_completas(a: &ProvaDesmontagem, b: &ProvaDesmontagem) -> bool {
    a.completa() && b.completa()
}

/// O que os logs dos dois lados dizem do caminho de
/// autenticação s2s: as linhas com o nome do caminho
/// entram na evidência; o resto é a base estrutural
/// (secure_auth ligado + âncora única).
fn caminho_dos_logs(par: &Par) -> String {
    let mut achados: Vec<String> = Vec::new();
    for (lado, logs) in [
        ("prosody", par.prosody.coletar_logs().unwrap_or_default()),
        ("burburinho", par.burb.coletar_logs().unwrap_or_default()),
    ] {
        for l in &logs {
            if linha_de_caminho(&l.texto) {
                achados.push(format!("{lado}: {}", l.texto.trim()));
            }
        }
    }
    if achados.is_empty() {
        "caminho não nomeado nos logs; EXTERNAL por construção (s2s_secure_auth no Prosody + âncora única da rodada: dialback não é aceito com autenticação segura ligada, e o Burburinho escolhe EXTERNAL com certificado confiável — medido no #9)".to_string()
    } else {
        format!("logs: {}", achados.join(" | "))
    }
}

/// Mensagem ida e volta entre os dois lados, com o
/// `from` certo nas duas pontas — o coração do S2/S4.
fn mensagem_ida_e_volta(par: &mut Par, rotulo: &str) -> Result<String, String> {
    let alice = par.alice.as_mut().ok_or("alice fora")?;
    alice
        .enviar_mensagem("carol@beta.test", &format!("{rotulo} ida"))
        .map_err(|e| format!("alice envia: {e:?}"))?;
    let carol = par.carol.as_mut().ok_or("carol fora")?;
    carol
        .esperar_mensagem("alice@alfa.test", &format!("{rotulo} ida"))
        .map_err(|e| format!("carol recebe: {e:?}"))?;
    carol
        .enviar_mensagem("alice@alfa.test", &format!("{rotulo} volta"))
        .map_err(|e| format!("carol envia: {e:?}"))?;
    let alice = par.alice.as_mut().ok_or("alice fora")?;
    alice
        .esperar_mensagem("carol@beta.test", &format!("{rotulo} volta"))
        .map_err(|e| format!("alice recebe a volta: {e:?}"))?;
    Ok("mensagem cruzou nos dois sentidos com o from certo".to_string())
}

fn encerrar(mut r: Roteiro<Par>, nome: &str, cenario_rotulo: &str) -> TrilhaResultado {
    if let Some(a) = r.estado.alice.as_mut() {
        let _ = a.sair();
    }
    if let Some(c) = r.estado.carol.as_mut() {
        let _ = c.sair();
    }
    let mut logs = r.estado.prosody.coletar_logs().unwrap_or_default();
    logs.extend(r.estado.burb.coletar_logs().unwrap_or_default());
    let p1 = r.estado.prosody.desmontar();
    let p2 = r.estado.burb.desmontar();
    r.estado.dns.parar();
    let sut = format!(
        "Prosody 0.12.4-1build3 (alfa.test) × Burburinho commit {} (beta.test), {cenario_rotulo}",
        r.estado.commit_burburinho
    );
    let (desmontagem, falha) = match (&p1, &p2) {
        (Ok(a), Ok(b)) => (
            Some(format!("prosody: {a:?} | burburinho: {b:?}")),
            if provas_completas(a, b) {
                None
            } else {
                Some(format!(
                    "prova de desmontagem incompleta: prosody {a:?}, burburinho {b:?}"
                ))
            },
        ),
        _ => (
            None,
            Some(format!(
                "desmontar falhou: prosody {p1:?}, burburinho {p2:?}"
            )),
        ),
    };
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

fn roteiro(
    nome: &str,
    cenario: CenarioCertificado,
    rotulo_cenario: &str,
    completa: bool,
) -> TrilhaResultado {
    let par = match subir_par(cenario) {
        Ok(p) => p,
        Err(e) => {
            // Sem o par de pé, nenhuma função roda: a
            // falha de subida é a célula da primeira
            // função e o resto é não-executado.
            let primeira = if completa { "S1" } else { "S4" };
            let mut r = Roteiro::novo(());
            r.passo(primeira, Via::S2s, move |_| Err(e));
            if completa {
                r.passo("S2", Via::S2s, |_| Ok(String::new()));
                r.passo("S3", Via::S2s, |_| Ok(String::new()));
            }
            return TrilhaResultado {
                nome: nome.to_string(),
                sut: format!("par não subiu ({rotulo_cenario})"),
                celulas: r.celulas,
                logs: Vec::new(),
                disco: None,
                desmontagem: None,
            };
        }
    };
    let mut r = Roteiro::novo(par);
    if completa {
        r.passo("S1", Via::S2s, |p| {
            let alice = p.alice.as_mut().ok_or("alice fora")?;
            let (info_b, items_b) = alice
                .consultar_disco_dominio(BETA)
                .map_err(|e| format!("alice lê o disco do beta: {e:?}"))?;
            if !info_b.contains("identity") {
                return Err(format!("disco#info do beta sem identidade: {info_b}"));
            }
            let carol = p.carol.as_mut().ok_or("carol fora")?;
            let (info_a, items_a) = carol
                .consultar_disco_dominio(ALFA)
                .map_err(|e| format!("carol lê o disco do alfa: {e:?}"))?;
            if !info_a.contains("identity") {
                return Err(format!("disco#info do alfa sem identidade: {info_a}"));
            }
            Ok(format!(
                "disco#info+items dos dois lados pela via s2s (beta: info {}B, items {}B; alfa: info {}B, items {}B)",
                info_b.len(),
                items_b.len(),
                info_a.len(),
                items_a.len()
            ))
        });

        r.passo("S2", Via::S2s, |p| {
            let base = mensagem_ida_e_volta(p, "inaugural")?;
            Ok(format!("{base}; {}", caminho_dos_logs(p)))
        });

        r.passo("S3", Via::S2s, |p| {
            {
                let alice = p.alice.as_mut().ok_or("alice fora")?;
                let carol = p.carol.as_mut().ok_or("carol fora")?;
                alice.anunciar_presenca().map_err(|e| format!("{e:?}"))?;
                carol.anunciar_presenca().map_err(|e| format!("{e:?}"))?;
                alice
                    .adicionar_roster("carol@beta.test")
                    .map_err(|e| format!("alice assina: {e:?}"))?;
                carol
                    .esperar_assinatura_de("alice@alfa.test")
                    .map_err(|e| format!("carol vê a assinatura: {e:?}"))?;
            }
            // A régua do não-vaza: antes do aceite, a
            // presença da alice não chega na carol. A
            // sonda é um segundo recurso da carol com
            // prazo curto, que espera e não recebe.
            let end_b = p.burb.enderecos().map_err(|e| format!("{e:?}"))?;
            let mut sonda = conectar_burburinho(&cfg_agente(
                end_b.c2s_starttls.ok_or("burburinho sem c2s")?,
                p.burb.ca_der(),
                BETA,
                "carol",
                "sonda",
                3,
            ))?;
            p.alice
                .as_mut()
                .ok_or("alice fora")?
                .anunciar_presenca()
                .map_err(|e| format!("{e:?}"))?;
            if sonda.esperar_presenca("alice@alfa.test", None).is_ok() {
                return Err(
                    "a presença da alice vazou pra carol antes do aceite".to_string(),
                );
            }
            sonda.sair().map_err(|e| format!("{e:?}"))?;
            // O aceite e a volta da assinatura.
            p.carol
                .as_mut()
                .ok_or("carol fora")?
                .aprovar_assinatura("alice@alfa.test")
                .map_err(|e| format!("carol aceita: {e:?}"))?;
            {
                let alice = p.alice.as_mut().ok_or("alice fora")?;
                alice
                    .esperar_assinatura_de("carol@beta.test")
                    .map_err(|e| format!("alice vê a volta: {e:?}"))?;
                alice
                    .aprovar_assinatura("carol@beta.test")
                    .map_err(|e| format!("alice aceita: {e:?}"))?;
                // E a presença cruza, nos dois sentidos.
                alice.anunciar_presenca().map_err(|e| format!("{e:?}"))?;
            }
            p.carol
                .as_mut()
                .ok_or("carol fora")?
                .esperar_presenca("alice@alfa.test", None)
                .map_err(|e| format!("carol vê a alice: {e:?}"))?;
            p.carol
                .as_mut()
                .ok_or("carol fora")?
                .anunciar_presenca()
                .map_err(|e| format!("{e:?}"))?;
            p.alice
                .as_mut()
                .ok_or("alice fora")?
                .esperar_presenca("carol@beta.test", None)
                .map_err(|e| format!("alice vê a carol: {e:?}"))?;
            Ok("assinatura e aceite nos dois sentidos; presença não vazou antes do aceite (sonda de 3 s) e cruzou nos dois sentidos depois".to_string())
        });
    } else {
        r.passo("S4", Via::S2s, |p| {
            let base = mensagem_ida_e_volta(p, "lets encrypt")?;
            Ok(format!(
                "{base}; os dois lados em certificado estilo Let's Encrypt (só serverAuth); {}",
                caminho_dos_logs(p)
            ))
        });
    }
    encerrar(r, nome, rotulo_cenario)
}

/// A trilha completa da federação: S1, S2 e S3 entre
/// os dois SUTs, com certificados completos na CA da
/// rodada.
pub fn completa() -> TrilhaResultado {
    roteiro(
        "s2s:federacao",
        CenarioCertificado::CaBancada,
        "certificados completos",
        true,
    )
}

/// A trilha do cenário estilo Let's Encrypt: S4 —
/// os dois lados com a folha só-`serverAuth`.
pub fn le() -> TrilhaResultado {
    roteiro(
        "s2s:federacao-le",
        CenarioCertificado::EstiloLetsEncrypt,
        "certificados estilo Let's Encrypt",
        false,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn cfg() -> ConfigConexao {
        cfg_agente(5222, Vec::new(), BETA, "carol", "celular", 1)
    }

    /// Roteiro de conexão: consome os resultados um a
    /// um e conta as chamadas — o dublê determinístico
    /// da guarda de repetição (família (c) do #30).
    fn roteiro(
        resultados: Vec<Result<(), String>>,
    ) -> (
        impl FnMut(&ConfigConexao) -> Result<(), String>,
        std::rc::Rc<RefCell<usize>>,
    ) {
        let chamadas = std::rc::Rc::new(RefCell::new(0));
        let contagem = chamadas.clone();
        let mut fila = resultados.into_iter();
        let conectar = move |_: &ConfigConexao| {
            *contagem.borrow_mut() += 1;
            fila.next().expect("roteiro esgotado")
        };
        (conectar, chamadas)
    }

    #[test]
    fn repeticao_so_no_handshake_ate_o_sucesso() {
        let (conectar, chamadas) = roteiro(vec![
            Err("handshake TLS falhou: EOF".to_string()),
            Err("handshake TLS falhou: EOF".to_string()),
            Ok(()),
        ]);
        let r = conectar_com_repeticao(&cfg(), conectar);
        assert!(r.is_ok(), "{r:?}");
        assert_eq!(*chamadas.borrow(), 3);
    }

    #[test]
    fn erro_de_outra_natureza_aborta_na_primeira() {
        let (conectar, chamadas) = roteiro(vec![
            Err("autenticação recusada".to_string()),
            Ok(()),
        ]);
        let r = conectar_com_repeticao(&cfg(), conectar);
        let erro = r.expect_err("erro de outra natureza não repete");
        assert!(erro.contains("tentativa 1"), "{erro}");
        assert!(erro.contains("carol"), "{erro}");
        assert_eq!(*chamadas.borrow(), 1);
    }

    #[test]
    fn handshake_persistente_para_em_cinco_tentativas() {
        let (conectar, chamadas) = roteiro(vec![
            Err("handshake TLS falhou".to_string()),
            Err("handshake TLS falhou".to_string()),
            Err("handshake TLS falhou".to_string()),
            Err("handshake TLS falhou".to_string()),
            Err("handshake TLS falhou".to_string()),
            Ok(()),
        ]);
        let r = conectar_com_repeticao(&cfg(), conectar);
        let erro = r.expect_err("cinco falhas seguidas desistem");
        assert!(erro.contains("tentativa 5"), "{erro}");
        assert_eq!(*chamadas.borrow(), 5);
    }

    #[test]
    fn sucesso_imediato_nao_repete() {
        let (conectar, chamadas) = roteiro(vec![Ok(())]);
        let r = conectar_com_repeticao(&cfg(), conectar);
        assert!(r.is_ok(), "{r:?}");
        assert_eq!(*chamadas.borrow(), 1);
    }

    #[test]
    fn linha_de_caminho_casa_um_ou_outro_termo() {
        // Família (d) do #30: um termo por vez basta.
        assert!(linha_de_caminho("s2sout: EXTERNAL authentication"));
        assert!(linha_de_caminho("authenticated as alfa.test"));
        assert!(linha_de_caminho("External Authenticated"));
        assert!(!linha_de_caminho("stream opened"));
        assert!(!linha_de_caminho(""));
    }

    #[test]
    fn provas_completas_exige_as_duas() {
        let completa = ProvaDesmontagem {
            processo_ausente: true,
            portas_livres: true,
            diretorio_removido: true,
        };
        let incompleta = ProvaDesmontagem {
            processo_ausente: true,
            portas_livres: false,
            diretorio_removido: true,
        };
        assert!(provas_completas(&completa, &completa));
        assert!(!provas_completas(&completa, &incompleta));
        assert!(!provas_completas(&incompleta, &completa));
        assert!(!provas_completas(&incompleta, &incompleta));
    }
}
