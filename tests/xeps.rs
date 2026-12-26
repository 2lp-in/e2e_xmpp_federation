//! Aceite do ticket #24: as trilhas de ProtoXEPs/XEPs
//! como cenários da matriz. A primeira leva estreia em
//! censo — nenhuma célula nasce `passa` nem `falha`:
//! o servidor está `sem implementação` (fonte nomeada)
//! e o cliente estreou `aguardando SUT` (o harness do
//! #12); com o harness entregue pelo #12, o censo do
//! cliente virou `sem implementação` também — a
//! atualização está no teste do #12 e neste.

use e2e_xmpp_federation::rodada::Resultado;
use e2e_xmpp_federation::rodada::censo::{
    catalogo_cliente, catalogo_servidor, censo_burburinho, censo_cochicho,
};
use e2e_xmpp_federation::rodada::matriz::consolidar_matriz;
use e2e_xmpp_federation::rodada::{Trilha, escrever_pacote, executar_rodada, placar_matriz};
use std::path::PathBuf;

const CODIGOS: [&str; 19] = [
    "CL1", "CL2", "CL3", "FV1", "FV2", "FV3", "FV4", "FV5", "FV6", "CI1", "CI2", "CI3", "CI4",
    "CI5", "CI6", "CI7", "SV1", "SV2", "SC1",
];

#[test]
fn catalogo_do_servidor_tem_as_19_linhas_sem_implementacao() {
    let linhas = catalogo_servidor();
    assert_eq!(linhas.len(), 19);
    let mut codigos: Vec<&str> = linhas.iter().map(|l| l.funcao).collect();
    codigos.sort_unstable();
    let mut esperado: Vec<&str> = CODIGOS.to_vec();
    esperado.sort_unstable();
    assert_eq!(codigos, esperado);
    for linha in &linhas {
        match &linha.resultado {
            Resultado::SemImplementacao(detalhe) => {
                assert!(
                    detalhe.contains("burburinho#"),
                    "{}: detalhe sem a fonte nomeada: {detalhe}",
                    linha.funcao
                );
            }
            outro => panic!(
                "{} devia ser censo, veio {:?}",
                linha.funcao,
                outro.rotulo()
            ),
        }
    }
}

#[test]
fn catalogo_do_cliente_sem_implementacao_com_harness_entregue() {
    let linhas = catalogo_cliente();
    assert_eq!(linhas.len(), 19);
    for linha in &linhas {
        match &linha.resultado {
            Resultado::SemImplementacao(detalhe) => {
                assert!(detalhe.contains("#12"), "{}: sem o marco #12", linha.funcao);
                assert!(
                    detalhe.contains("lauda#"),
                    "{}: sem o ticket de origem: {detalhe}",
                    linha.funcao
                );
            }
            outro => panic!(
                "{} devia ser sem implementação (harness entregue pelo #12), veio {:?}",
                linha.funcao,
                outro.rotulo()
            ),
        }
    }
    let codigos_cliente: Vec<&str> = linhas.iter().map(|l| l.funcao).collect();
    let codigos_servidor: Vec<&str> = catalogo_servidor().iter().map(|l| l.funcao).collect();
    assert_eq!(codigos_cliente, codigos_servidor);
}

#[test]
fn trilhas_de_censo_nao_tem_falha_e_entram_na_matriz() {
    let t_servidor = censo_burburinho();
    let t_cliente = censo_cochicho();
    assert_eq!(t_servidor.nome, "c2s:burburinho-protoxeps");
    assert_eq!(t_cliente.nome, "c2s:cochicho-protoxeps");
    assert!(!t_servidor.tem_falha());
    assert!(!t_cliente.tem_falha());
    assert_eq!(t_servidor.celulas.len(), 19);
    assert_eq!(t_cliente.celulas.len(), 19);

    // A rodada de censo pelo runner escreve o pacote e
    // a consolidação enxerga as 38 células novas.
    let raiz = dir_temporaria();
    let sessoes = raiz.join("sessions");
    std::fs::create_dir_all(&sessoes).expect("sessions");
    let rodada = executar_rodada(vec![Trilha::CensoBurburinho, Trilha::CensoCochicho]);
    assert_eq!(rodada.codigo_saida(), 0);
    escrever_pacote(
        &rodada,
        &sessoes,
        "2026-12-26",
        "censo-protoxeps",
        "runner --trilha c2s:burburinho-protoxeps --trilha c2s:cochicho-protoxeps",
    )
    .expect("pacote do censo");
    let entradas =
        consolidar_matriz(&sessoes, &raiz.join("matriz-consolidada.md")).expect("consolida");
    assert_eq!(entradas.len(), 38);
    assert_eq!(
        entradas
            .iter()
            .filter(|e| e.estado == "sem implementação")
            .count(),
        38
    );
    assert_eq!(
        entradas
            .iter()
            .filter(|e| e.estado == "aguardando SUT")
            .count(),
        0
    );
}

#[test]
fn nomes_das_trilhas_e_placar_da_rodada_de_censo() {
    assert_eq!(Trilha::CensoBurburinho.nome(), "c2s:burburinho-protoxeps");
    assert_eq!(Trilha::CensoCochicho.nome(), "c2s:cochicho-protoxeps");
    let rodada = executar_rodada(vec![Trilha::CensoBurburinho, Trilha::CensoCochicho]);
    let placar = placar_matriz(&rodada);
    // As funções fora da coreografia canônica aparecem
    // na matriz do placar, com os dois estados de censo.
    assert!(
        placar.contains("| CI1 |"),
        "placar sem a linha CI1:\n{placar}"
    );
    assert!(placar.contains("sem implementação"), "{placar}");
    assert!(!placar.contains("aguardando SUT"), "{placar}");
    // E nenhuma função canônica ausente da rodada
    // entra na tabela.
    assert!(!placar.contains("| C1 |"), "{placar}");
}

fn dir_temporaria() -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "e2e-xeps-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("relógio")
            .as_nanos()
    ));
    std::fs::create_dir_all(&d).expect("cria dir");
    d
}
