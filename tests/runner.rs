//! Aceite do ticket #10: o runner de comando único e o
//! pacote de auditoria em matriz (trilhas × funções).
//! A coreografia como biblioteca mora em `rodada`; estes
//! testes provam a orquestração (para na primeira
//! falha, desmonta, escreve o pacote) e o formato.

use e2e_xmpp_federation::driver::{
    AnuncioDisco, Capacidades, CenarioCertificado, Driver, Enderecos, ErroDriver, LinhaLog,
    Pedido, ProvaDesmontagem,
};
use e2e_xmpp_federation::falso::DriverFalso;
use e2e_xmpp_federation::rodada::{
    Resultado, Trilha, Via, escrever_pacote, executar_rodada, placar_matriz,
};
use std::path::PathBuf;

fn pedido() -> Pedido {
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
        },
    }
}

fn dir_temporaria(rotulo: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "e2e-runner-{rotulo}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("cria dir");
    d
}

/// Um driver defeituoso sob medida: delega ao falso,
/// mas a leitura de disco explode — a falha injetada
/// no meio da trilha de contrato.
struct DiscoQuebrado(DriverFalso);

impl Driver for DiscoQuebrado {
    fn provisionar(&mut self, pedido: &Pedido) -> Result<(), ErroDriver> {
        self.0.provisionar(pedido)
    }
    fn criar_conta(&mut self, usuario: &str, senha: &str) -> Result<(), ErroDriver> {
        self.0.criar_conta(usuario, senha)
    }
    fn enderecos(&self) -> Result<Enderecos, ErroDriver> {
        self.0.enderecos()
    }
    fn ler_disco(&mut self) -> Result<AnuncioDisco, ErroDriver> {
        Err(ErroDriver::Disco("falha injetada pelo teste".to_string()))
    }
    fn coletar_logs(&self) -> Result<Vec<LinhaLog>, ErroDriver> {
        self.0.coletar_logs()
    }
    fn desmontar(&mut self) -> Result<ProvaDesmontagem, ErroDriver> {
        self.0.desmontar()
    }
    fn capacidades(&self) -> &Capacidades {
        self.0.capacidades()
    }
}

#[test]
fn trilha_de_contrato_do_falso_passa_e_vira_matriz() {
    let rodada = executar_rodada(vec![Trilha::ContratoFalso]);
    assert!(!rodada.tem_falha(), "rodada: {rodada:?}");
    assert_eq!(rodada.codigo_saida(), 0);
    let t = rodada.trilha("contrato:falso").expect("trilha falso");
    let disco = t.celula("disco").expect("celula disco");
    assert_eq!(disco.via, Via::Contrato);
    assert!(matches!(disco.resultado, Resultado::Passa), "{disco:?}");

    let matriz = placar_matriz(&rodada);
    assert!(matriz.contains("contrato:falso"), "{matriz}");
    assert!(matriz.contains("disco"), "{matriz}");
    assert!(matriz.contains("contrato · passa"), "{matriz}");
}

#[test]
fn pacote_da_rodada_sai_completo() {
    let rodada = executar_rodada(vec![Trilha::ContratoFalso]);
    let base = dir_temporaria("pacote");
    let pacote = escrever_pacote(
        &rodada,
        &base,
        "2026-12-25",
        "teste10",
        "runner --trilha contrato:falso",
    )
    .expect("escreve pacote");
    let placar = std::fs::read_to_string(pacote.join("placar.md")).expect("placar");
    assert!(placar.contains("contrato:falso"), "{placar}");
    let transcript = std::fs::read_to_string(pacote.join("transcript.md")).expect("transcript");
    assert!(transcript.contains("contrato:falso"), "{transcript}");
    let arts: Vec<_> = std::fs::read_dir(pacote.join("artifacts"))
        .expect("artifacts")
        .collect();
    assert!(!arts.is_empty(), "artifacts vazio");
}

#[test]
fn falha_injetada_para_na_funcao_desmonta_e_registra() {
    let rodada = executar_rodada(vec![
        Trilha::Contrato {
            nome: "contrato:quebrado".to_string(),
            driver: Box::new(DiscoQuebrado(DriverFalso::new())),
            pedido: pedido(),
            divergencia_disco: None,
        },
        Trilha::ContratoFalso,
    ]);
    assert!(rodada.tem_falha());
    assert_eq!(rodada.codigo_saida(), 1);
    let (trilha_parada, funcao_parada) = rodada.parada.clone().expect("parada registrada");
    assert_eq!(trilha_parada, "contrato:quebrado");
    assert_eq!(funcao_parada, "disco");

    // A trilha quebrada desmontou mesmo parando no meio.
    let quebrada = rodada.trilha("contrato:quebrado").expect("trilha");
    assert!(
        quebrada.desmontagem.is_some(),
        "sem prova de desmontagem: {quebrada:?}"
    );
    let disco = quebrada.celula("disco").expect("celula disco");
    assert!(matches!(disco.resultado, Resultado::Falha(_)), "{disco:?}");
    // E as funções depois da falha não executaram.
    let logs = quebrada.celula("logs").expect("celula logs");
    assert!(
        matches!(logs.resultado, Resultado::NaoExecutado),
        "{logs:?}"
    );
    // A segunda trilha nem começou.
    assert!(rodada.trilha("contrato:falso").is_none());

    // O pacote da rodada vermelha também sai, com a
    // parada nomeada no placar.
    let base = dir_temporaria("vermelha");
    let pacote = escrever_pacote(&rodada, &base, "2026-12-25", "teste10v", "runner")
        .expect("escreve pacote vermelho");
    let placar = std::fs::read_to_string(pacote.join("placar.md")).expect("placar");
    assert!(placar.contains("contrato · falha"), "{placar}");
}

#[test]
fn rodada_real_com_as_duas_trilhas_c2s() {
    let rodada = executar_rodada(vec![Trilha::C2sProsody, Trilha::C2sBurburinho]);
    assert!(!rodada.tem_falha(), "rodada: {rodada:?}");
    let prosody = rodada.trilha("c2s:prosody").expect("trilha prosody");
    let c7p = prosody.celula("C7").expect("C7 prosody");
    assert!(matches!(c7p.resultado, Resultado::Passa), "{c7p:?}");
    let burb = rodada.trilha("c2s:burburinho").expect("trilha burburinho");
    let c7b = burb.celula("C7").expect("C7 burburinho");
    match &c7b.resultado {
        Resultado::Divergencia { ticket, .. } => assert_eq!(*ticket, "burburinho#68"),
        outro => panic!("C7 do burburinho devia ser a divergência do #68: {outro:?}"),
    }
    let matriz = placar_matriz(&rodada);
    assert!(
        matriz.contains("divergência nomeada (burburinho#68)"),
        "{matriz}"
    );
}
