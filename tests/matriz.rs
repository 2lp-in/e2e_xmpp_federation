//! Aceite do ticket #23: a matriz consolidada viva.
//! A consolidação lê os pacotes publicados em
//! `docs/sessions/`, monta visão atual e histórico sem
//! reescrever placar antigo, e reconhece os estados de
//! censo do ADENDO-001.

use e2e_xmpp_federation::rodada::matriz::{consolidar_matriz, ler_pacote};
use e2e_xmpp_federation::rodada::{Resultado, Trilha, escrever_pacote, executar_rodada};
use std::path::{Path, PathBuf};

fn dir_temporaria(rotulo: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "e2e-matriz-{rotulo}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("relógio")
            .as_nanos()
    ));
    std::fs::create_dir_all(&d).expect("cria dir");
    d
}

fn escreve_pacote(base: &Path, nome: &str, placar: &str) -> PathBuf {
    let pacote = base.join(nome);
    std::fs::create_dir_all(&pacote).expect("cria pacote");
    std::fs::write(pacote.join("placar.md"), placar).expect("escreve placar");
    pacote
}

const PLACAR_INAUGURAL: &str = "\
# Placar da rodada 2026-12-25-inaugural

## Trilha c2s:exemplo — Servidor Exemplo 1.0

- **C1** (c2s): passa — login observado
- **C7** (c2s): divergência nomeada (burburinho#68) — forma divergente medida
";

const PLACAR_NOVO: &str = "\
# Placar da rodada 2026-12-26-nova

## Trilha c2s:exemplo — Servidor Exemplo 1.0

- **C1** (c2s): falha — login recusado nesta rodada
- **C7** (c2s): passa — carbons na forma da régua
- **X1** (c2s): sem implementação — fonte: manifesto do SUT, sem a capacidade na versão medida
- **X2** (s2s): aguardando SUT — depende de exemplo#12
- **X3** (c2s): não se aplica — função s2s por desenho
";

#[test]
fn estados_de_censo_tem_rotulo_e_detalhe() {
    let sem = Resultado::SemImplementacao("fonte nomeada".to_string());
    assert_eq!(sem.rotulo(), "sem implementação");
    assert_eq!(sem.detalhe(), Some("fonte nomeada"));

    let espera = Resultado::AguardandoSut("depende de exemplo#12".to_string());
    assert_eq!(espera.rotulo(), "aguardando SUT");
    assert_eq!(espera.detalhe(), Some("depende de exemplo#12"));

    let nao_aplica = Resultado::NaoSeAplica("função de outra via".to_string());
    assert_eq!(nao_aplica.rotulo(), "não se aplica");
    assert_eq!(nao_aplica.detalhe(), Some("função de outra via"));
}

#[test]
fn ler_pacote_extrai_celulas_do_bloco_da_trilha() {
    let base = dir_temporaria("leitura");
    let pacote = escreve_pacote(&base, "2026-12-25-inaugural", PLACAR_INAUGURAL);
    let entradas = ler_pacote(&pacote).expect("lê pacote");
    assert_eq!(entradas.len(), 2);
    assert_eq!(entradas[0].funcao, "C1");
    assert_eq!(entradas[0].trilha, "c2s:exemplo");
    assert_eq!(entradas[0].estado, "passa");
    assert_eq!(entradas[1].funcao, "C7");
    assert!(entradas[1].estado.contains("burburinho#68"));
    assert_eq!(entradas[1].pacote, "2026-12-25-inaugural");
}

#[test]
fn consolidacao_preserva_historico_e_atualiza_so_a_visao() {
    let base = dir_temporaria("consolida");
    let antigo = escreve_pacote(&base, "2026-12-25-inaugural", PLACAR_INAUGURAL);
    let placar_antigo = std::fs::read_to_string(antigo.join("placar.md")).expect("placar antigo");
    escreve_pacote(&base, "2026-12-26-nova", PLACAR_NOVO);
    let saida = base.parent().expect("pai").join(format!(
        "matriz-{}-{}.md",
        std::process::id(),
        "consolida"
    ));

    let entradas = consolidar_matriz(&base, &saida).expect("consolida");
    assert_eq!(entradas.len(), 7);
    let matriz = std::fs::read_to_string(&saida).expect("matriz");

    // Histórico: as duas medições de C1 continuam lá.
    assert_eq!(matriz.matches("login observado").count(), 1);
    assert_eq!(matriz.matches("login recusado nesta rodada").count(), 1);
    // Visão atual: C1 aponta para a rodada mais recente.
    assert!(matriz.contains("falha · 2026-12-26"), "{matriz}");
    assert!(matriz.contains("passa · 2026-12-26"), "{matriz}");
    // Os censos entram nomeados, sem virar falha.
    assert!(matriz.contains("sem implementação"), "{matriz}");
    assert!(matriz.contains("aguardando SUT"), "{matriz}");
    assert!(matriz.contains("exemplo#12"), "{matriz}");
    // O pacote antigo não foi tocado.
    assert_eq!(
        std::fs::read_to_string(antigo.join("placar.md")).expect("relê placar"),
        placar_antigo
    );

    // Importar de novo é idempotente: mesmo arquivo,
    // sem duplicar o histórico.
    let entradas2 = consolidar_matriz(&base, &saida).expect("reconsolida");
    assert_eq!(entradas2.len(), entradas.len());
    assert_eq!(
        std::fs::read_to_string(&saida).expect("relê matriz"),
        matriz
    );
}

#[test]
fn nome_de_pacote_malformado_nao_vira_data() {
    // A data do pacote só existe na forma completa
    // AAAA-MM-DD-<id>: nome que satisfaz parte das
    // condições não carrega data nenhuma.
    let base = dir_temporaria("data-malformada");
    for nome in [
        "2026-12-25",
        "abcd-12-25-x",
        "2026/12/25-x",
        "2026-1x-25-y",
        "2026-12-2x-y",
        "202612-25-dezembro",
    ] {
        let pacote = escreve_pacote(&base, nome, PLACAR_INAUGURAL);
        let entradas = ler_pacote(&pacote).expect("lê pacote");
        assert_eq!(entradas[0].data, "data não declarada", "nome: {nome}");
    }
    let pacote = escreve_pacote(&base, "2026-12-25-bem-formado", PLACAR_INAUGURAL);
    let entradas = ler_pacote(&pacote).expect("lê pacote");
    assert_eq!(entradas[0].data, "2026-12-25");
}

#[test]
fn funcoes_novas_ordenam_depois_das_canonicas_e_entre_si() {
    let base = dir_temporaria("ordem");
    let placar = "\
# Placar da rodada 2026-12-26-ordem

## Trilha c2s:exemplo — Servidor Exemplo 1.0

- **ZZ9** (c2s): passa — função nova z
- **C2** (c2s): passa — bind
- **AA0** (c2s): passa — função nova a
- **C1** (c2s): passa — login
";
    escreve_pacote(&base, "2026-12-26-ordem", placar);
    let saida =
        base.parent()
            .expect("pai")
            .join(format!("matriz-{}-{}.md", std::process::id(), "ordem"));
    consolidar_matriz(&base, &saida).expect("consolida");
    let matriz = std::fs::read_to_string(&saida).expect("matriz");
    let pos = |f: &str| matriz.find(&format!("| {f} |")).expect("linha da função");
    assert!(pos("C1") < pos("C2"), "{matriz}");
    assert!(pos("C2") < pos("AA0"), "{matriz}");
    assert!(pos("AA0") < pos("ZZ9"), "{matriz}");
}

#[test]
fn celula_de_censo_na_visao_atual_carrega_o_detalhe_e_a_contagem() {
    let base = dir_temporaria("censo-visao");
    escreve_pacote(&base, "2026-12-26-nova", PLACAR_NOVO);
    let saida =
        base.parent()
            .expect("pai")
            .join(format!("matriz-{}-{}.md", std::process::id(), "censo"));
    consolidar_matriz(&base, &saida).expect("consolida");
    let matriz = std::fs::read_to_string(&saida).expect("matriz");
    // O detalhe do censo (a fonte, a espera nomeada)
    // faz parte da célula na visão atual.
    assert!(
        matriz.contains("sem implementação · 2026-12-26 · [pacote](sessions/2026-12-26-nova/placar.md) · fonte: manifesto do SUT"),
        "{matriz}"
    );
    assert!(
        matriz.contains("aguardando SUT · 2026-12-26 · [pacote](sessions/2026-12-26-nova/placar.md) · depende de exemplo#12"),
        "{matriz}"
    );
    // A contagem por estado é a contagem de verdade.
    assert!(matriz.contains("- Visão atual — passa: 1"), "{matriz}");
    assert!(
        matriz.contains("- Visão atual — sem implementação: 1"),
        "{matriz}"
    );
    assert!(
        matriz.contains("- Visão atual — aguardando SUT: 1"),
        "{matriz}"
    );
}

#[test]
fn diretorio_sem_placar_nao_e_pacote() {
    // Um diretório vizinho sem placar.md (artefato de
    // outra ferramenta, pacote pela metade) não é
    // pacote: a consolidação o ignora em vez de quebrar.
    let base = dir_temporaria("sem-placar");
    std::fs::create_dir_all(base.join("2026-12-26-pela-metade")).expect("dir vazio");
    escreve_pacote(&base, "2026-12-25-inaugural", PLACAR_INAUGURAL);
    let saida = base.parent().expect("pai").join(format!(
        "matriz-{}-{}.md",
        std::process::id(),
        "sem-placar"
    ));
    let entradas = consolidar_matriz(&base, &saida).expect("consolida ignorando o vizinho");
    assert_eq!(entradas.len(), 2);
}

#[test]
fn escrever_pacote_novo_tambem_atualiza_a_matriz() {
    let raiz = dir_temporaria("integracao");
    let sessoes = raiz.join("sessions");
    std::fs::create_dir_all(&sessoes).expect("sessions");
    escreve_pacote(&sessoes, "2026-12-25-inaugural", PLACAR_INAUGURAL);

    let rodada = executar_rodada(vec![Trilha::ContratoFalso]);
    let pacote = escrever_pacote(
        &rodada,
        &sessoes,
        "2026-12-26",
        "matriz-viva",
        "runner --trilha contrato:falso",
    )
    .expect("escreve pacote");
    assert!(pacote.join("placar.md").exists());

    let matriz_path = raiz.join("matriz-consolidada.md");
    let matriz = std::fs::read_to_string(&matriz_path)
        .expect("o runner deve manter docs/matriz-consolidada.md ao lado das sessions");
    assert!(matriz.contains("2026-12-25-inaugural"), "{matriz}");
    assert!(matriz.contains("2026-12-26-matriz-viva"), "{matriz}");
    assert!(matriz.contains("contrato:falso"), "{matriz}");
}
