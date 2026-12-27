//! Suíte de contrato dos drivers (ticket #5): o aceite pede os
//! dois lados — o driver falso passa inteira; um driver cuja
//! desmontagem não desmonta falha no item certo.

use e2e_xmpp_federation::contrato::{ITEM_DESMONTAR, executar_suite};
use e2e_xmpp_federation::driver::{
    AnuncioDisco, Capacidades, CenarioCertificado, Driver, Enderecos, ErroDriver, LinhaLog, Pedido,
    ProvaDesmontagem,
};
use e2e_xmpp_federation::falso::DriverFalso;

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

#[test]
fn driver_falso_passa_na_suite_inteira() {
    let mut d = DriverFalso::new();
    let rel = executar_suite(&mut d, &pedido());
    assert!(
        rel.aprovado(),
        "itens reprovados: {:?}",
        rel.reprovados().collect::<Vec<_>>()
    );
    assert_eq!(rel.total(), 8);
}

#[test]
fn driver_falso_recusa_operacao_antes_de_provisionar() {
    let mut d = DriverFalso::new();
    let e = d.criar_conta("alice", "senha-de-bancada").unwrap_err();
    assert_eq!(e.codigo(), "ERR_PROVISIONAMENTO");
    let e = d.enderecos().unwrap_err();
    assert_eq!(e.codigo(), "ERR_ENDERECO");
}

#[test]
fn driver_falso_recusa_conta_duplicada() {
    let mut d = DriverFalso::new();
    d.provisionar(&pedido()).unwrap();
    d.criar_conta("alice", "senha-de-bancada").unwrap();
    let e = d.criar_conta("alice", "outra-senha").unwrap_err();
    assert_eq!(e.codigo(), "ERR_CONTA");
}

#[test]
fn driver_falso_anuncia_o_dominio_no_disco() {
    let mut d = DriverFalso::new();
    d.provisionar(&pedido()).unwrap();
    let disco = d.ler_disco().unwrap();
    assert!(disco.info.contains("alfa.test"), "info: {}", disco.info);
    assert!(disco.info.contains("urn:xmpp:mam:2"));
    assert!(disco.info.contains("urn:xmpp:carbons:2"));
}

#[test]
fn driver_falso_guarda_o_cenario_de_certificado() {
    let mut d = DriverFalso::new();
    let mut p = pedido();
    p.cenario = CenarioCertificado::EstiloLetsEncrypt;
    d.provisionar(&p).unwrap();
    assert_eq!(d.cenario(), Some(CenarioCertificado::EstiloLetsEncrypt));
}

/// Driver propositalmente quebrado: a desmontagem devolve a
/// prova sem desmontar de verdade — a instância segue viva.
struct DriverQuebrado {
    interno: DriverFalso,
}

impl Driver for DriverQuebrado {
    fn provisionar(&mut self, pedido: &Pedido) -> Result<(), ErroDriver> {
        self.interno.provisionar(pedido)
    }
    fn criar_conta(&mut self, usuario: &str, senha: &str) -> Result<(), ErroDriver> {
        self.interno.criar_conta(usuario, senha)
    }
    fn enderecos(&self) -> Result<Enderecos, ErroDriver> {
        self.interno.enderecos()
    }
    fn ler_disco(&mut self) -> Result<AnuncioDisco, ErroDriver> {
        self.interno.ler_disco()
    }
    fn coletar_logs(&self) -> Result<Vec<LinhaLog>, ErroDriver> {
        self.interno.coletar_logs()
    }
    fn desmontar(&mut self) -> Result<ProvaDesmontagem, ErroDriver> {
        // A mentira: prova completa sem desmontar nada.
        Ok(ProvaDesmontagem {
            processo_ausente: true,
            portas_livres: true,
            diretorio_removido: true,
        })
    }
    fn capacidades(&self) -> &Capacidades {
        self.interno.capacidades()
    }
}

#[test]
fn driver_que_nao_desmonta_falha_no_item_desmontar() {
    let mut d = DriverQuebrado {
        interno: DriverFalso::new(),
    };
    let rel = executar_suite(&mut d, &pedido());
    assert!(!rel.aprovado());
    let reprovados: Vec<&str> = rel.reprovados().collect();
    assert_eq!(
        reprovados,
        vec![ITEM_DESMONTAR],
        "a suíte tem que apontar o item da desmontagem, e só ele: {reprovados:?}"
    );
}
