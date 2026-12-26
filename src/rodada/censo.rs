//! O censo das ProtoXEPs (ticket #24): as linhas de
//! função da primeira leva entram na matriz pelo
//! estado que o ADENDO-001 reserva pra capacidade que
//! ainda não está no fio — `sem implementação` no
//! servidor, `aguardando SUT` no cliente. Censo não é
//! medição: nenhuma célula daqui executou asserção, e
//! nenhuma nasce `passa` ou `falha`. O cadastro e a
//! régua moram em `docs/xeps.md`.

use super::{Celula, Resultado, TrilhaResultado, Via};

/// Uma linha do cadastro: o código estável da função,
/// o nome observável e o resultado de censo com a
/// evidência (a fonte da ausência ou o gate).
pub struct LinhaCenso {
    pub funcao: &'static str,
    pub nome: &'static str,
    pub resultado: Resultado,
}

/// A tabela da primeira leva: código, nome, ticket de
/// origem no servidor (Burburinho) e no cliente (Lauda).
/// É a mesma tabela de `docs/xeps.md` — mudar um lado
/// sem o outro é divergência de cadastro.
const LEVA: &[(&str, &str, &str, &str)] = &[
    (
        "CL1",
        "canais leves: habilitar o canal por sessão",
        "burburinho#43",
        "lauda#283",
    ),
    (
        "CL2",
        "canais leves: retenção com CSI",
        "burburinho#43",
        "lauda#283",
    ),
    (
        "CL3",
        "canais leves: entrega adiada (<deferred/>)",
        "burburinho#43",
        "lauda#283",
    ),
    (
        "FV1",
        "fediverse: vínculo — start, authorize, finish",
        "burburinho#44",
        "lauda#284",
    ),
    (
        "FV2",
        "fediverse: vínculo — discoverable",
        "burburinho#44",
        "lauda#284",
    ),
    (
        "FV3",
        "fediverse: vínculo — unlink",
        "burburinho#44",
        "lauda#284",
    ),
    ("FV4", "fediverse: directory", "burburinho#45", "lauda#284"),
    ("FV5", "fediverse: ask", "burburinho#45", "lauda#284"),
    (
        "FV6",
        "fediverse: inbox, confirm e <changed/>",
        "burburinho#45",
        "lauda#284",
    ),
    ("CI1", "círculos: leitura", "burburinho#46", "lauda#285"),
    (
        "CI2",
        "círculos: criação e convite",
        "burburinho#46",
        "lauda#285",
    ),
    (
        "CI3",
        "círculos: sala e roster",
        "burburinho#46",
        "lauda#285",
    ),
    ("CI4", "círculos: papéis", "burburinho#47", "lauda#285"),
    (
        "CI5",
        "círculos: transferência de dono",
        "burburinho#47",
        "lauda#285",
    ),
    ("CI6", "círculos: remoção", "burburinho#47", "lauda#285"),
    (
        "CI7",
        "círculos: escopos de saída",
        "burburinho#47",
        "lauda#285",
    ),
    (
        "SV1",
        "supervisionadas: guardian e comandos",
        "burburinho#48",
        "lauda#286",
    ),
    (
        "SV2",
        "supervisionadas: enforcement",
        "burburinho#48",
        "lauda#286",
    ),
    (
        "SC1",
        "agendadas: agendar e entregar na hora marcada",
        "burburinho#49",
        "lauda#287",
    ),
];

/// O catálogo do servidor: cada linha `sem
/// implementação`, com a fonte da ausência nomeada —
/// o ticket de origem aberto e a conferência de que
/// nenhum namespace da leva está no código medido.
pub fn catalogo_servidor() -> Vec<LinhaCenso> {
    LEVA.iter()
        .map(|(funcao, nome, origem, _)| LinhaCenso {
            funcao,
            nome,
            resultado: Resultado::SemImplementacao(format!(
                "fonte: {origem} aberto e nenhum namespace urn:xmpp:isacloud:* \
                 no código do Burburinho (censo de 2026-12-26)"
            )),
        })
        .collect()
}

/// O catálogo do cliente: as mesmas linhas, agora
/// `sem implementação` — o harness do Cochicho como
/// cliente sob teste foi entregue (ticket #12), e a
/// ausência passou a ser do cliente na versão
/// medida: nenhum namespace da leva está no
/// `cochicho-core` do commit pinado da main do
/// Lauda, e os tickets da leva seguem abertos lá.
pub fn catalogo_cliente() -> Vec<LinhaCenso> {
    LEVA.iter()
        .map(|(funcao, nome, _, origem)| LinhaCenso {
            funcao,
            nome,
            resultado: Resultado::SemImplementacao(format!(
                "harness do Cochicho entregue (#12); nenhum namespace urn:xmpp:isacloud:* \
                 no cochicho-core do commit pinado da main do Lauda e {origem} aberto \
                 (censo de 2026-12-26)"
            )),
        })
        .collect()
}

fn trilha(nome: &str, sut: &str, linhas: Vec<LinhaCenso>) -> TrilhaResultado {
    TrilhaResultado {
        nome: nome.to_string(),
        sut: sut.to_string(),
        celulas: linhas
            .into_iter()
            .map(|l| Celula {
                funcao: l.funcao,
                via: Via::C2s,
                resultado: l.resultado,
                evidencia: l.nome.to_string(),
            })
            .collect(),
        logs: Vec::new(),
        disco: None,
        desmontagem: None,
    }
}

/// A trilha de censo do servidor.
pub fn censo_burburinho() -> TrilhaResultado {
    trilha(
        "c2s:burburinho-protoxeps",
        "Burburinho (censo de ProtoXEPs, sem execução no fio)",
        catalogo_servidor(),
    )
}

/// A trilha de censo do cliente.
pub fn censo_cochicho() -> TrilhaResultado {
    trilha(
        "c2s:cochicho-protoxeps",
        "Cochicho via Lauda (censo de ProtoXEPs, com o harness do #12)",
        catalogo_cliente(),
    )
}
