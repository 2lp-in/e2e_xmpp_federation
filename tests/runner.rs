//! Aceite do ticket #10: o runner de comando único e o
//! pacote de auditoria em matriz (trilhas × funções).
//! A coreografia como biblioteca mora em `rodada`; estes
//! testes provam a orquestração (para na primeira
//! falha, desmonta, escreve o pacote) e o formato.

use e2e_xmpp_federation::driver::{
    AnuncioDisco, Capacidades, CenarioCertificado, Driver, Enderecos, ErroDriver, LinhaLog, Pedido,
    ProvaDesmontagem,
};
use e2e_xmpp_federation::falso::DriverFalso;
use e2e_xmpp_federation::rodada::{
    Celula, Resultado, Rodada, Roteiro, Trilha, TrilhaResultado, Via, escrever_pacote,
    executar_rodada, placar_matriz,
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
            pep: false,
        },
    }
}

fn dir_temporaria(rotulo: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("e2e-runner-{rotulo}-{}", std::process::id()));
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

// ——— Testes de unidade da rodada, escritos na ph7 do
// #10 pros mutantes que escaparam da primeira passada
// (detalhe(), tem_falha(), nome(), parou() e o detalhe
// no bloco do placar não eram discriminados por nenhum
// teste de orquestração).

#[test]
fn detalhe_de_cada_resultado() {
    assert_eq!(Resultado::Passa.detalhe(), None);
    assert_eq!(Resultado::NaoExecutado.detalhe(), None);
    assert_eq!(
        Resultado::Falha("erro x".to_string()).detalhe(),
        Some("erro x")
    );
    assert_eq!(
        Resultado::Divergencia {
            ticket: "repo#1",
            detalhe: "forma y".to_string(),
        }
        .detalhe(),
        Some("forma y")
    );
    assert_eq!(
        Resultado::NaoSuportado("sem suporte".to_string()).detalhe(),
        Some("sem suporte")
    );
}

#[test]
fn tem_falha_da_trilha_decide_mesmo_sem_parada() {
    // Uma trilha com falha e nenhuma parada registrada:
    // quem decide é o tem_falha() da trilha — com o `||`
    // trocado por `&&`, ou o tem_falha() da trilha
    // forçado a false, esta rodada sairia limpa.
    let quebrada = TrilhaResultado {
        nome: "manual".to_string(),
        sut: "manual".to_string(),
        celulas: vec![Celula::falha("C1", Via::C2s, "erro manual")],
        logs: Vec::new(),
        disco: None,
        desmontagem: None,
    };
    assert!(quebrada.tem_falha());
    let rodada = Rodada {
        trilhas: vec![quebrada],
        parada: None,
    };
    assert!(rodada.tem_falha());
    assert_eq!(rodada.codigo_saida(), 1);

    let limpa = Rodada {
        trilhas: vec![TrilhaResultado {
            nome: "manual".to_string(),
            sut: "manual".to_string(),
            celulas: vec![Celula::passa("C1", Via::C2s, "foi")],
            logs: Vec::new(),
            disco: None,
            desmontagem: None,
        }],
        parada: None,
    };
    assert!(!limpa.tem_falha());
    assert_eq!(limpa.codigo_saida(), 0);
}

#[test]
fn nome_de_cada_trilha() {
    assert_eq!(Trilha::ContratoFalso.nome(), "contrato:falso");
    assert_eq!(
        Trilha::Contrato {
            nome: "contrato:x".to_string(),
            driver: Box::new(DriverFalso::new()),
            pedido: pedido(),
            divergencia_disco: None,
        }
        .nome(),
        "contrato:x"
    );
    assert_eq!(Trilha::C2sProsody.nome(), "c2s:prosody");
    assert_eq!(Trilha::C2sBurburinho.nome(), "c2s:burburinho");
    assert_eq!(Trilha::S2sProsody.nome(), "s2s:prosody");
    assert_eq!(Trilha::S2sBurburinho.nome(), "s2s:burburinho");
}

#[test]
fn roteiro_para_na_primeira_falha() {
    let mut r = Roteiro::novo(());
    assert!(!r.parou());
    r.passo("C1", Via::C2s, |_| Ok("foi".to_string()));
    assert!(!r.parou());
    r.passo("C2", Via::C2s, |_| Err("quebrou".to_string()));
    assert!(r.parou());
    r.passo("C3", Via::C2s, |_| Ok("não devia rodar".to_string()));
    assert!(matches!(r.celulas[2].resultado, Resultado::NaoExecutado));
}

#[test]
fn pacote_mostra_o_detalhe_da_falha_no_bloco_da_trilha() {
    // O bloco por trilha do placar.md carrega o detalhe
    // da célula (o `— <detalhe>` depois do resultado):
    // sem ele, o pacote perde o porquê da falha.
    let rodada = Rodada {
        trilhas: vec![TrilhaResultado {
            nome: "manual".to_string(),
            sut: "manual".to_string(),
            celulas: vec![Celula::falha("C1", Via::C2s, "detalhe-visivel-no-placar")],
            logs: Vec::new(),
            disco: None,
            desmontagem: None,
        }],
        parada: Some(("manual".to_string(), "C1")),
    };
    let base = dir_temporaria("detalhe");
    let pacote = escrever_pacote(&rodada, &base, "2026-12-25", "teste10d", "runner")
        .expect("escreve pacote");
    let placar = std::fs::read_to_string(pacote.join("placar.md")).expect("placar");
    assert!(placar.contains("— detalhe-visivel-no-placar"), "{placar}");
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

#[test]
fn binario_com_trilha_desconhecida_sai_com_erro_e_uso() {
    // O binário é a porta da rodada: argumento ruim não
    // pode sair com sucesso disfarçado — a mutação do
    // diff do #7 mostrou `uso()` trocável por
    // `Default::default()` (ExitCode de sucesso) sem
    // nenhum teste notar. Quem cobra é o processo
    // de verdade, pelo executável que o cargo compila.
    let saida = std::process::Command::new(env!("CARGO_BIN_EXE_runner"))
        .args(["--trilha", "c2s:inexistente"])
        .output()
        .expect("roda o binário");
    assert!(
        !saida.status.success(),
        "trilha desconhecida devia sair com erro: {saida:?}"
    );
    let texto = String::from_utf8_lossy(&saida.stderr).into_owned()
        + &String::from_utf8_lossy(&saida.stdout);
    assert!(
        texto.contains("uso: runner"),
        "a saída devia trazer o uso: {texto}"
    );
}
