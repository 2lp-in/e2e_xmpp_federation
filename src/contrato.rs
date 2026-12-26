//! A suíte de contrato da SPEC-001: o mesmo conjunto de
//! itens roda contra qualquer driver. Driver novo só entra
//! na matriz quando a suíte passa inteira contra ele.

use crate::driver::{Driver, ErroDriver, Pedido};
use crate::rodada::com_repeticao;

pub const ITEM_CAPACIDADES: &str = "capacidades-declaradas";
pub const ITEM_PROVISIONAR: &str = "provisionar";
pub const ITEM_ENDERECOS: &str = "enderecos";
pub const ITEM_CRIAR_CONTA: &str = "criar-conta";
pub const ITEM_DISCO: &str = "disco";
pub const ITEM_LOGS: &str = "logs";
pub const ITEM_DESMONTAR: &str = "desmontar";
pub const ITEM_POS_DESMONTAGEM: &str = "pos-desmontagem";

/// O relatório da suíte: um resultado por item nomeado.
#[derive(Debug)]
pub struct RelatorioSuite {
    itens: Vec<(&'static str, Result<(), String>)>,
}

impl RelatorioSuite {
    pub fn aprovado(&self) -> bool {
        self.itens.iter().all(|(_, r)| r.is_ok())
    }

    pub fn total(&self) -> usize {
        self.itens.len()
    }

    pub fn reprovados(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.itens
            .iter()
            .filter(|(_, r)| r.is_err())
            .map(|(nome, _)| *nome)
    }

    pub fn resultado(&self, nome: &str) -> Option<&Result<(), String>> {
        self.itens.iter().find(|(n, _)| *n == nome).map(|(_, r)| r)
    }
}

fn item(
    itens: &mut Vec<(&'static str, Result<(), String>)>,
    nome: &'static str,
    ok: bool,
    ev: String,
) {
    itens.push((nome, if ok { Ok(()) } else { Err(ev) }));
}

/// Executa a suíte inteira contra um driver, na ordem dos
/// itens nomeados de `docs/drivers.md`.
pub fn executar_suite(d: &mut dyn Driver, pedido: &Pedido) -> RelatorioSuite {
    let mut itens = Vec::new();

    // Provisionar é a pré-condição de quase tudo; o resultado
    // dele é o item 2, conferido com o efeito no estado.
    let primeiro = d.provisionar(pedido);

    // 1. capacidades-declaradas: o manifesto adotado é o do pedido.
    let caps_ok = d.capacidades() == &pedido.capacidades;
    item(
        &mut itens,
        ITEM_CAPACIDADES,
        caps_ok,
        format!(
            "capacidades do driver {:?} != pedidas {:?}",
            d.capacidades(),
            pedido.capacidades
        ),
    );

    // 2. provisionar: aceito, e o segundo provisionar é recusado
    // com o erro nomeado.
    let segundo = d.provisionar(pedido);
    let segundo_ok = segundo
        .as_ref()
        .map(|_| false)
        .unwrap_or_else(|e| e.codigo() == "ERR_PROVISIONAMENTO");
    item(
        &mut itens,
        ITEM_PROVISIONAR,
        primeiro.is_ok() && segundo_ok,
        format!("primeiro={primeiro:?} segundo={segundo:?}"),
    );

    // 3. enderecos: presentes, distintos e não-zero pros
    // transportes declarados.
    let (end_ok, end_ev) = match d.enderecos() {
        Ok(e) => {
            let mut portas = vec![e.c2s_starttls, e.s2s_starttls];
            if pedido.capacidades.direct_tls {
                portas.push(e.c2s_direct_tls);
                portas.push(e.s2s_direct_tls);
            }
            if pedido.capacidades.websocket {
                portas.push(e.c2s_websocket);
            }
            let presentes = portas.iter().all(|p| p.is_some_and(|v| v != 0));
            let valores: Vec<u16> = portas.iter().flatten().copied().collect();
            let mut distintos = valores.clone();
            distintos.sort_unstable();
            distintos.dedup();
            (
                !e.host.is_empty() && presentes && distintos.len() == valores.len(),
                format!("enderecos={e:?}"),
            )
        }
        Err(e) => (false, format!("enderecos falhou: {e}")),
    };
    item(&mut itens, ITEM_ENDERECOS, end_ok, end_ev);

    // 4. criar-conta: cria, e duplicar é ERR_CONTA.
    let c1 = d.criar_conta("alice", "senha-de-bancada");
    let c2 = d.criar_conta("alice", "senha-de-bancada");
    let dup_ok = c2
        .as_ref()
        .map(|_| false)
        .unwrap_or_else(|e| e.codigo() == "ERR_CONTA");
    item(
        &mut itens,
        ITEM_CRIAR_CONTA,
        c1.is_ok() && dup_ok,
        format!("criar={c1:?} duplicar={c2:?}"),
    );

    // 5. disco: o anúncio cru contém o domínio provisionado.
    // A consulta entra na régua de repetição registrada
    // (SPEC-001, ticket #35): é leitura idempotente, e o
    // erro de leitura Timeout sob contenção não é o
    // servidor devendo nada — repete a consulta inteira
    // até o teto; erro de outra natureza reprova na
    // hora, e o esgotamento reprova com as tentativas
    // na evidência.
    let (disco_ok, disco_ev) = match com_repeticao(
        |e: &ErroDriver| e.codigo() == "ERR_DISCO" && format!("{e}").contains("Timeout"),
        |_| d.ler_disco(),
    ) {
        Ok((a, tentativas)) => (
            a.info.contains(&pedido.dominio),
            if tentativas > 1 {
                format!("info={} (disco na tentativa {tentativas})", a.info)
            } else {
                format!("info={}", a.info)
            },
        ),
        Err((e, tentativas)) => (
            false,
            if tentativas > 1 {
                format!("disco falhou após {tentativas} tentativas: {e}")
            } else {
                format!("disco falhou: {e}")
            },
        ),
    };
    item(&mut itens, ITEM_DISCO, disco_ok, disco_ev);

    // 6. logs: há linhas desde o provisionar, em ordem de instante.
    let (logs_ok, logs_ev) = match d.coletar_logs() {
        Ok(l) => {
            let ordenado = l.windows(2).all(|w| w[0].instante < w[1].instante);
            (!l.is_empty() && ordenado, format!("{} linhas", l.len()))
        }
        Err(e) => (false, format!("logs falharam: {e}")),
    };
    item(&mut itens, ITEM_LOGS, logs_ok, logs_ev);

    // 7. desmontar: a prova confere os três fatos E a instância
    // parou de responder como provisionada (endereços e contas
    // viram erro nomeado). Prova sem efeito reprova aqui.
    let (desm_ok, desm_ev) = match d.desmontar() {
        Ok(prova) => {
            let end_err = d.enderecos().is_err();
            let conta_err = d.criar_conta("mallory", "senha-de-bancada").is_err();
            (
                prova.completa() && end_err && conta_err,
                format!("prova={prova:?} enderecos_pos={end_err} conta_pos={conta_err}"),
            )
        }
        Err(e) => (false, format!("desmontar falhou: {e}")),
    };
    item(&mut itens, ITEM_DESMONTAR, desm_ok, desm_ev);

    // 8. pos-desmontagem: os logs sobrevivem pra auditoria.
    let (pos_ok, pos_ev) = match d.coletar_logs() {
        Ok(l) => (!l.is_empty(), format!("{} linhas após desmontar", l.len())),
        Err(e) => (false, format!("logs após desmontar falharam: {e}")),
    };
    item(&mut itens, ITEM_POS_DESMONTAGEM, pos_ok, pos_ev);

    RelatorioSuite { itens }
}
