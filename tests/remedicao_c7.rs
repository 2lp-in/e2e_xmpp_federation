//! Aceite do ticket #37: a remedição da célula C7
//! contra o Burburinho descartável construído da
//! main dele pós-correção do burburinho#68 (merge
//! 3d34b61). A coreografia inteira até o C7 passa
//! pelo C5, que está bloqueado por timeout sob
//! contenção (ticket #35) — então a remedição mede o
//! passo C7 focado, com as mesmas operações e a
//! mesma classificação da guarda do roteiro: a
//! forma que chegar no recurso de prioridade −1 é
//! classificada em original (a divergência antiga)
//! ou cópia `received` (a forma corrigida).
//!
//! Com `E2E_PACOTE_SAIDA` no ambiente, o teste também
//! publica o pacote da remedição nesse diretório de
//! sessões (é assim que a rodada real do #37 pousa
//! em `docs/sessions/`); sem a variável, só mede.

use e2e_xmpp_federation::agente::{Agente, ConfigConexao, EntregaBare};
use e2e_xmpp_federation::burburinho::BurburinhoDriver;
use e2e_xmpp_federation::driver::{Capacidades, CenarioCertificado, Driver, Pedido};
use e2e_xmpp_federation::rodada::{
    Celula, Resultado, Rodada, TrilhaResultado, Via, escrever_pacote,
};
use std::path::PathBuf;
use std::time::Duration;

const COMMIT_POS_CORRECAO: &str = "3d34b617e56784d068904f954b52b21a51d2941c";
const SENHA: &str = "senha-de-bancada";
const DOMINIO: &str = "alfa.test";

static TRAVA: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn cfg(d: &BurburinhoDriver, usuario: &str, recurso: &str) -> ConfigConexao {
    let e = d.enderecos().expect("enderecos");
    ConfigConexao {
        host: "127.0.0.1".to_string(),
        porta: e.c2s_starttls.expect("porta c2s"),
        dominio: DOMINIO.to_string(),
        usuario: usuario.to_string(),
        senha: SENHA.to_string(),
        recurso: recurso.to_string(),
        ca_der: d.ca_der(),
        sm: false,
        timeout: Duration::from_secs(10),
    }
}

fn conectar(d: &BurburinhoDriver, usuario: &str, recurso: &str) -> Agente {
    let mut tentativas = 0;
    loop {
        tentativas += 1;
        match Agente::conectar_starttls(&cfg(d, usuario, recurso)) {
            Ok(a) => return a,
            Err(e) if tentativas < 5 && format!("{e}").contains("handshake TLS falhou") => {
                continue;
            }
            Err(e) => panic!("conectar {usuario}/{recurso}: {e:?}"),
        }
    }
}

/// O cenário do C7, ponta a ponta: devolve a célula
/// medida e a prova de desmontagem da instância.
fn medir_c7() -> (Celula, TrilhaResultado) {
    let mut d = BurburinhoDriver::novo();
    let pedido = Pedido {
        dominio: DOMINIO.to_string(),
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
    };
    d.provisionar(&pedido).expect("provisionar");
    d.criar_conta("alice", SENHA).expect("conta alice");
    d.criar_conta("bob", SENHA).expect("conta bob");
    let commit = d
        .commit_sob_teste()
        .map(|c| c.to_string())
        .unwrap_or_else(|| "desconhecido".to_string());

    let mut alice = conectar(&d, "alice", "celular");
    let mut bob = conectar(&d, "bob", "celular");
    let mut tablet = conectar(&d, "alice", "tablet");
    tablet.ligar_carbons().expect("carbons no tablet");
    tablet
        .anunciar_presenca_prioridade(-1)
        .expect("prioridade -1");
    alice.anunciar_presenca().expect("presença da alice");
    // Sincronização da corrida medida na primeira
    // rodada do #37: sem uma barreira, a mensagem do
    // bob pode ser roteada antes de o servidor
    // processar a prioridade −1 do tablet — e a forma
    // medida vira a antiga sem divergência nenhuma no
    // SUT. A barreira é um iq na PRÓPRIA sessão do
    // tablet: as stanzas de uma sessão são processadas
    // em ordem, então a resposta prova que a presença
    // pousou. (O eco da presença pra outra sessão do
    // mesmo JID não existe neste servidor — medido:
    // a espera dele estourou o prazo.)
    tablet
        .consultar_disco_dominio(DOMINIO)
        .expect("a barreira de iq na sessão do tablet");
    bob.enviar_mensagem("alice@alfa.test", "copia pra familia")
        .expect("bob manda pro bare");
    // O original pousa no recurso principal.
    alice
        .esperar_mensagem("bob@alfa.test", "copia pra familia")
        .expect("original no recurso principal");
    // E o tablet recebe UMA das duas formas: a
    // classificação é a medição.
    let resultado = match tablet
        .esperar_entrega_bare("copia pra familia")
        .expect("a entrega no tablet tinha que chegar de alguma forma")
    {
        EntregaBare::CarbonRecebido(_) => {
            // A cópia `sent` segue cobrada na forma nova.
            alice
                .enviar_mensagem("bob@alfa.test", "saindo com copia")
                .expect("alice manda");
            tablet
                .esperar_carbon("saindo com copia")
                .expect("cópia sent no tablet");
            Resultado::Passa
        }
        EntregaBare::Original(_) => Resultado::Divergencia {
            ticket: "burburinho#68",
            detalhe: "C7-chegada: original entregue ao recurso de prioridade −1, sem cópia received (a forma antiga reapareceu na main pós-correção)".to_string(),
        },
    };
    let evidencia = match &resultado {
        Resultado::Passa => {
            "original no recurso principal, cópia received no tablet de prioridade −1, cópia sent ok"
                .to_string()
        }
        outro => outro.detalhe().unwrap_or_default().to_string(),
    };
    let _ = alice.sair();
    let _ = bob.sair();
    let _ = tablet.sair();
    let logs = d.coletar_logs().unwrap_or_default();
    let prova = d.desmontar().expect("desmontar");
    assert!(prova.completa(), "desmontagem incompleta: {prova:?}");
    let celula = Celula {
        funcao: "C7",
        via: Via::C2s,
        resultado,
        evidencia,
    };
    let trilha = TrilhaResultado {
        nome: "c2s:burburinho".to_string(),
        sut: format!("Burburinho (commit {commit})"),
        celulas: vec![celula.clone()],
        logs,
        disco: None,
        desmontagem: Some(format!("{prova:?}")),
    };
    (celula, trilha)
}

#[test]
fn c7_passa_contra_a_main_pos_correcao() {
    let _trava = TRAVA.lock().unwrap_or_else(|e| e.into_inner());
    let sobrescreveu = std::env::var_os("E2E_BURBURINHO_COMMIT").is_none();
    if sobrescreveu {
        // SAFETY: a trava serializa este binário; a
        // medição é sequencial por desenho.
        unsafe { std::env::set_var("E2E_BURBURINHO_COMMIT", COMMIT_POS_CORRECAO) };
    }
    let (celula, trilha) = medir_c7();
    if sobrescreveu {
        // SAFETY: idem — restaura o ambiente.
        unsafe { std::env::remove_var("E2E_BURBURINHO_COMMIT") };
    }
    assert!(
        trilha.sut.contains("3d34b617"),
        "a remedição tinha que medir o commit pós-correção: {}",
        trilha.sut
    );
    if let Ok(saida) = std::env::var("E2E_PACOTE_SAIDA") {
        let rodada = Rodada {
            trilhas: vec![trilha],
            parada: None,
        };
        escrever_pacote(
            &rodada,
            &PathBuf::from(saida),
            "2026-12-26",
            "remedicao-c7",
            "E2E_BURBURINHO_COMMIT=3d34b61 cargo test --test remedicao_c7 (rodada focada do #37)",
        )
        .expect("publicar o pacote da remedição");
    }
    assert!(
        matches!(celula.resultado, Resultado::Passa),
        "C7 tinha que passar contra a main pós-correção, veio {} — {}",
        celula.resultado.rotulo(),
        celula.resultado.detalhe().unwrap_or_default()
    );
}
