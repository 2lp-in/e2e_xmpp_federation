//! Aceite do ticket #35: a régua de repetição registrada
//! (SPEC-001) aplicada aos dois membros medidos da
//! família de prazos fixos sob contenção — o passo C5
//! das trilhas c2s (entrega offline) e a consulta de
//! disco da suíte de contrato.
//!
//! A régua, cobrada aqui peça a peça: teto de 5
//! tentativas; repete só a falha de prazo nomeada; a
//! asserção de cada tentativa é a do passo original;
//! tentativas à mostra na evidência; esgotamento é
//! falha visível, com as tentativas registradas — nunca
//! passa silencioso.

use e2e_xmpp_federation::contrato::{ITEM_DISCO, executar_suite};
use e2e_xmpp_federation::driver::{
    AnuncioDisco, Capacidades, CenarioCertificado, Driver, Enderecos, ErroDriver, LinhaLog, Pedido,
    ProvaDesmontagem,
};
use e2e_xmpp_federation::falso::DriverFalso;
use e2e_xmpp_federation::rodada::{
    MAX_TENTATIVAS, Resultado, Trilha, TrilhaResultado, com_repeticao, executar_rodada,
};
use std::sync::Mutex;

/// Os testes de trilha deste arquivo sobem servidores
/// reais e dividem a máquina: um de cada vez, como nos
/// demais arquivos de aceite.
static TRAVA: Mutex<()> = Mutex::new(());

fn travar() -> std::sync::MutexGuard<'static, ()> {
    TRAVA.lock().unwrap_or_else(|e| e.into_inner())
}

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

// ————————————————— A régua, isolada —————————————————

#[derive(Debug, PartialEq)]
enum Falha {
    Prazo,
    Dura,
}

#[test]
fn regua_repete_so_o_prazo_e_devolve_a_tentativa_do_sucesso() {
    let mut chamadas: Vec<u32> = Vec::new();
    let r = com_repeticao(
        |e: &Falha| *e == Falha::Prazo,
        |n| {
            chamadas.push(n);
            if n < 3 {
                Err(Falha::Prazo)
            } else {
                Ok("entregue")
            }
        },
    );
    assert_eq!(r, Ok(("entregue", 3)));
    assert_eq!(chamadas, vec![1, 2, 3], "uma chamada por tentativa");
}

#[test]
fn regua_nao_repete_falha_que_nao_e_de_prazo() {
    let mut chamadas: Vec<u32> = Vec::new();
    let r = com_repeticao(
        |e: &Falha| *e == Falha::Prazo,
        |n| {
            chamadas.push(n);
            Err::<(), _>(Falha::Dura)
        },
    );
    assert_eq!(r, Err((Falha::Dura, 1)));
    assert_eq!(chamadas, vec![1], "falha dura encerra na hora");
}

#[test]
fn regua_esgota_no_teto_de_cinco_com_as_tentativas_contadas() {
    assert_eq!(MAX_TENTATIVAS, 5, "o teto é o da régua do burburinho#65");
    let mut chamadas: Vec<u32> = Vec::new();
    let r = com_repeticao(
        |e: &Falha| *e == Falha::Prazo,
        |n| {
            chamadas.push(n);
            Err::<(), _>(Falha::Prazo)
        },
    );
    assert_eq!(r, Err((Falha::Prazo, MAX_TENTATIVAS)));
    assert_eq!(chamadas, vec![1, 2, 3, 4, 5]);
}

// —————————————— O disco da suíte de contrato ——————————————

/// Driver defeituoso sob medida: o disco falha com o
/// erro de leitura `Timeout` nas primeiras `falhas`
/// chamadas e delega ao falso nas seguintes; com
/// `falhas = usize::MAX`, falha sempre. `erro_dura`
/// troca a falha por uma que não é de prazo. As
/// chamadas ficam contadas pra régua ser conferida.
struct DiscoInstavel {
    base: DriverFalso,
    falhas: usize,
    erro_duro: bool,
    chamadas: usize,
}

impl DiscoInstavel {
    fn novo(falhas: usize, erro_duro: bool) -> Self {
        DiscoInstavel {
            base: DriverFalso::new(),
            falhas,
            erro_duro,
            chamadas: 0,
        }
    }
}

impl Driver for DiscoInstavel {
    fn provisionar(&mut self, pedido: &Pedido) -> Result<(), ErroDriver> {
        self.base.provisionar(pedido)
    }
    fn criar_conta(&mut self, usuario: &str, senha: &str) -> Result<(), ErroDriver> {
        self.base.criar_conta(usuario, senha)
    }
    fn enderecos(&self) -> Result<Enderecos, ErroDriver> {
        self.base.enderecos()
    }
    fn ler_disco(&mut self) -> Result<AnuncioDisco, ErroDriver> {
        self.chamadas += 1;
        if self.chamadas <= self.falhas {
            if self.erro_duro {
                return Err(ErroDriver::Disco(
                    "sem starttls nas features: <stream:features/>".to_string(),
                ));
            }
            return Err(ErroDriver::Disco("leitura: Timeout".to_string()));
        }
        self.base.ler_disco()
    }
    fn coletar_logs(&self) -> Result<Vec<LinhaLog>, ErroDriver> {
        self.base.coletar_logs()
    }
    fn desmontar(&mut self) -> Result<ProvaDesmontagem, ErroDriver> {
        self.base.desmontar()
    }
    fn capacidades(&self) -> &Capacidades {
        self.base.capacidades()
    }
}

#[test]
fn disco_repete_o_timeout_e_passa_na_terceira_tentativa() {
    let mut d = DiscoInstavel::novo(2, false);
    let rel = executar_suite(&mut d, &pedido());
    assert!(
        matches!(rel.resultado(ITEM_DISCO), Some(Ok(()))),
        "disco devia passar depois dos timeouts: {:?}",
        rel.resultado(ITEM_DISCO)
    );
    assert_eq!(d.chamadas, 3, "duas falhas de prazo e o sucesso");
}

#[test]
fn disco_esgotado_falha_a_mostra_com_as_tentativas() {
    let mut d = DiscoInstavel::novo(usize::MAX, false);
    let rel = executar_suite(&mut d, &pedido());
    let ev = match rel.resultado(ITEM_DISCO) {
        Some(Err(ev)) => ev.clone(),
        outro => panic!("disco devia falhar no esgotamento: {outro:?}"),
    };
    assert_eq!(
        d.chamadas, 5,
        "a régua para no teto mesmo com o erro persistindo"
    );
    assert!(
        ev.contains("após 5 tentativas") && ev.contains("Timeout"),
        "a falha registra as tentativas e o último erro: {ev}"
    );
}

#[test]
fn disco_nao_repete_erro_que_nao_e_de_prazo() {
    let mut d = DiscoInstavel::novo(usize::MAX, true);
    let rel = executar_suite(&mut d, &pedido());
    let ev = match rel.resultado(ITEM_DISCO) {
        Some(Err(ev)) => ev.clone(),
        outro => panic!("erro duro devia reprovar o item: {outro:?}"),
    };
    assert_eq!(d.chamadas, 1, "erro que não é de prazo não repete");
    assert!(
        ev.contains("sem starttls") && !ev.contains("tentativas"),
        "a evidência é a do erro original, sem registro de tentativas: {ev}"
    );
}

#[test]
fn disco_da_trilha_de_contrato_repete_o_timeout_e_passa() {
    let rodada = executar_rodada(vec![Trilha::Contrato {
        nome: "contrato:instavel".to_string(),
        driver: Box::new(DiscoInstavel::novo(2, false)),
        pedido: pedido(),
        divergencia_disco: None,
    }]);
    let t = rodada.trilha("contrato:instavel").expect("trilha");
    let c = t.celula(ITEM_DISCO).expect("célula disco");
    assert!(
        matches!(c.resultado, Resultado::Passa),
        "o disco devia passar na terceira tentativa: {}",
        c.evidencia
    );
}

#[test]
fn disco_da_trilha_de_contrato_esgotado_falha_com_tentativas() {
    let rodada = executar_rodada(vec![Trilha::Contrato {
        nome: "contrato:mudo".to_string(),
        driver: Box::new(DiscoInstavel::novo(usize::MAX, false)),
        pedido: pedido(),
        divergencia_disco: None,
    }]);
    let t = rodada.trilha("contrato:mudo").expect("trilha");
    let c = t.celula(ITEM_DISCO).expect("célula disco");
    assert!(
        matches!(c.resultado, Resultado::Falha(_)),
        "o disco devia falhar no esgotamento: {c:?}"
    );
    assert!(
        c.evidencia.contains("após 5 tentativas"),
        "a falha registra as tentativas: {}",
        c.evidencia
    );
}

#[test]
fn disco_da_trilha_de_contrato_nao_repete_erro_que_nao_e_de_prazo() {
    let rodada = executar_rodada(vec![Trilha::Contrato {
        nome: "contrato:duro".to_string(),
        driver: Box::new(DiscoInstavel::novo(usize::MAX, true)),
        pedido: pedido(),
        divergencia_disco: None,
    }]);
    let t = rodada.trilha("contrato:duro").expect("trilha");
    let c = t.celula(ITEM_DISCO).expect("célula disco");
    assert!(
        matches!(c.resultado, Resultado::Falha(_)),
        "erro duro devia reprovar o disco: {c:?}"
    );
    assert!(
        !c.evidencia.contains("tentativas"),
        "a evidência é a do erro original, sem registro de tentativas: {}",
        c.evidencia
    );
}

// —————————————— O C5 nas trilhas reais ——————————————

fn celula_c5(t: &TrilhaResultado) -> e2e_xmpp_federation::rodada::Celula {
    t.celula("C5").expect("a trilha tem célula C5").clone()
}

#[test]
fn c5_do_burburinho_registra_a_tentativa_na_evidencia() {
    let _trava = travar();
    let t = e2e_xmpp_federation::rodada::c2s::burburinho();
    let c = celula_c5(&t);
    assert!(
        matches!(c.resultado, Resultado::Passa),
        "C5 devia passar: {}",
        c.evidencia
    );
    assert!(
        c.evidencia.contains("tentativa"),
        "a evidência registra a tentativa da entrega: {}",
        c.evidencia
    );
}

#[test]
fn c5_do_prosody_registra_a_tentativa_na_evidencia() {
    let _trava = travar();
    let t = e2e_xmpp_federation::rodada::c2s::prosody();
    let c = celula_c5(&t);
    assert!(
        matches!(c.resultado, Resultado::Passa),
        "C5 devia passar: {}",
        c.evidencia
    );
    assert!(
        c.evidencia.contains("tentativa"),
        "a evidência registra a tentativa da entrega: {}",
        c.evidencia
    );
}
