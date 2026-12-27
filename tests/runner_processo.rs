//! O binário `runner` como processo (ticket #28):
//! os caminhos de `main` que a biblioteca não cobre —
//! trilha padrão, nome do pacote, e as recusas de
//! uso (código de saída 2).

use std::path::PathBuf;
use std::process::Command;

fn dir_saida(rotulo: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("e2e-processo-{rotulo}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("cria dir de saída");
    d
}

fn rodar(args: &[String]) -> (Option<i32>, String) {
    let saida = Command::new(env!("CARGO_BIN_EXE_runner"))
        .args(args)
        .output()
        .expect("executa o runner");
    (
        saida.status.code(),
        String::from_utf8_lossy(&saida.stdout).into_owned(),
    )
}

#[test]
fn sem_trilha_roda_o_padrao_e_escreve_o_pacote() {
    let dir = dir_saida("padrao");
    let (codigo, _) = rodar(&["--saida".into(), dir.to_string_lossy().into_owned()]);
    assert_eq!(codigo, Some(0));
    let pacotes: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("lê a saída")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_dir())
        .collect();
    assert_eq!(pacotes.len(), 1, "{pacotes:?}");
    assert!(
        pacotes[0].join("placar.md").exists(),
        "o pacote tem o placar"
    );
}

#[test]
fn data_e_id_nomeiam_o_pacote() {
    let dir = dir_saida("nomeado");
    let (codigo, _) = rodar(&[
        "--trilha".into(),
        "contrato:falso".into(),
        "--data".into(),
        "2020-02-29".into(),
        "--id".into(),
        "abc".into(),
        "--saida".into(),
        dir.to_string_lossy().into_owned(),
    ]);
    assert_eq!(codigo, Some(0));
    assert!(dir.join("2020-02-29-abc").join("placar.md").exists());
}

#[test]
fn trilha_desconhecida_sai_2() {
    let (codigo, _) = rodar(&["--trilha".into(), "nao-existe".into()]);
    assert_eq!(codigo, Some(2));
}

#[test]
fn flag_sem_valor_sai_2() {
    let (codigo, _) = rodar(&["--trilha".into()]);
    assert_eq!(codigo, Some(2));
    let (codigo, _) = rodar(&["--data".into()]);
    assert_eq!(codigo, Some(2));
    let (codigo, _) = rodar(&["--saida".into()]);
    assert_eq!(codigo, Some(2));
}

#[test]
fn argumento_desconhecido_sai_2() {
    let (codigo, _) = rodar(&["--nada".into()]);
    assert_eq!(codigo, Some(2));
}
