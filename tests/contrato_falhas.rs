//! Testes que matam os mutantes escapados da primeira rodada
//! de mutação do ticket #5: cada item da suíte de contrato é
//! exercitado também pelo lado da reprovação, com um driver
//! defeituoso sob medida pra aquele item.

use e2e_xmpp_federation::contrato::{
    ITEM_CRIAR_CONTA, ITEM_DESMONTAR, ITEM_DISCO, ITEM_ENDERECOS, ITEM_LOGS, ITEM_PROVISIONAR,
    executar_suite,
};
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

/// Base delegante: cada driver defeituoso sobrescreve um método.
struct Base(DriverFalso);

impl Driver for Base {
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
        self.0.ler_disco()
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
fn prova_desmontagem_completa_exige_os_tres_fatos() {
    let completa = ProvaDesmontagem {
        processo_ausente: true,
        portas_livres: true,
        diretorio_removido: true,
    };
    assert!(completa.completa());
    for parcial in [
        ProvaDesmontagem {
            processo_ausente: false,
            ..completa
        },
        ProvaDesmontagem {
            portas_livres: false,
            ..completa
        },
        ProvaDesmontagem {
            diretorio_removido: false,
            ..completa
        },
    ] {
        assert!(!parcial.completa(), "{parcial:?}");
    }
}

#[test]
fn erro_carrega_codigo_e_evidencia() {
    let e = ErroDriver::Conta("conta duplicada: alice".to_string());
    assert_eq!(e.codigo(), "ERR_CONTA");
    assert_eq!(e.evidencia(), "conta duplicada: alice");
    assert_eq!(format!("{e}"), "ERR_CONTA: conta duplicada: alice");
}

#[test]
fn relatorio_responde_por_item() {
    let mut d = DriverFalso::new();
    let rel = executar_suite(&mut d, &pedido());
    assert!(matches!(rel.resultado(ITEM_DISCO), Some(Ok(()))));
    assert!(rel.resultado("item-que-nao-existe").is_none());
}

struct SemProvisionar(Base);
impl Driver for SemProvisionar {
    fn provisionar(&mut self, _pedido: &Pedido) -> Result<(), ErroDriver> {
        Err(ErroDriver::Provisionamento(
            "recusado pelo driver".to_string(),
        ))
    }
    fn criar_conta(&mut self, u: &str, s: &str) -> Result<(), ErroDriver> {
        self.0.criar_conta(u, s)
    }
    fn enderecos(&self) -> Result<Enderecos, ErroDriver> {
        self.0.enderecos()
    }
    fn ler_disco(&mut self) -> Result<AnuncioDisco, ErroDriver> {
        self.0.ler_disco()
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
fn quem_nao_provisiona_reprova_no_item_provisionar() {
    let mut d = SemProvisionar(Base(DriverFalso::new()));
    let rel = executar_suite(&mut d, &pedido());
    assert!(rel.reprovados().any(|i| i == ITEM_PROVISIONAR));
    assert!(matches!(rel.resultado(ITEM_PROVISIONAR), Some(Err(_))));
}

struct EnderecosDuplicados(Base);
impl Driver for EnderecosDuplicados {
    fn provisionar(&mut self, p: &Pedido) -> Result<(), ErroDriver> {
        self.0.provisionar(p)
    }
    fn criar_conta(&mut self, u: &str, s: &str) -> Result<(), ErroDriver> {
        self.0.criar_conta(u, s)
    }
    fn enderecos(&self) -> Result<Enderecos, ErroDriver> {
        let mut e = self.0.enderecos()?;
        e.s2s_starttls = e.c2s_starttls;
        Ok(e)
    }
    fn ler_disco(&mut self) -> Result<AnuncioDisco, ErroDriver> {
        self.0.ler_disco()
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
fn portas_duplicadas_reprovam_no_item_enderecos() {
    let mut d = EnderecosDuplicados(Base(DriverFalso::new()));
    let rel = executar_suite(&mut d, &pedido());
    assert!(rel.reprovados().any(|i| i == ITEM_ENDERECOS));
}

struct ContaAceitaTudo(Base);
impl Driver for ContaAceitaTudo {
    fn provisionar(&mut self, p: &Pedido) -> Result<(), ErroDriver> {
        self.0.provisionar(p)
    }
    fn criar_conta(&mut self, _u: &str, _s: &str) -> Result<(), ErroDriver> {
        Ok(())
    }
    fn enderecos(&self) -> Result<Enderecos, ErroDriver> {
        self.0.enderecos()
    }
    fn ler_disco(&mut self) -> Result<AnuncioDisco, ErroDriver> {
        self.0.ler_disco()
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
fn conta_duplicada_aceita_reprova_no_item_criar_conta() {
    let mut d = ContaAceitaTudo(Base(DriverFalso::new()));
    let rel = executar_suite(&mut d, &pedido());
    assert!(rel.reprovados().any(|i| i == ITEM_CRIAR_CONTA));
}

struct LogsParados(Base);
impl Driver for LogsParados {
    fn provisionar(&mut self, p: &Pedido) -> Result<(), ErroDriver> {
        self.0.provisionar(p)
    }
    fn criar_conta(&mut self, u: &str, s: &str) -> Result<(), ErroDriver> {
        self.0.criar_conta(u, s)
    }
    fn enderecos(&self) -> Result<Enderecos, ErroDriver> {
        self.0.enderecos()
    }
    fn ler_disco(&mut self) -> Result<AnuncioDisco, ErroDriver> {
        self.0.ler_disco()
    }
    fn coletar_logs(&self) -> Result<Vec<LinhaLog>, ErroDriver> {
        Ok(vec![
            LinhaLog {
                instante: 1,
                texto: "a".to_string(),
            },
            LinhaLog {
                instante: 1,
                texto: "b".to_string(),
            },
        ])
    }
    fn desmontar(&mut self) -> Result<ProvaDesmontagem, ErroDriver> {
        self.0.desmontar()
    }
    fn capacidades(&self) -> &Capacidades {
        self.0.capacidades()
    }
}

#[test]
fn instantes_repetidos_reprovam_no_item_logs() {
    let mut d = LogsParados(Base(DriverFalso::new()));
    let rel = executar_suite(&mut d, &pedido());
    assert!(rel.reprovados().any(|i| i == ITEM_LOGS));
}

struct LogsVazios(Base);
impl Driver for LogsVazios {
    fn provisionar(&mut self, p: &Pedido) -> Result<(), ErroDriver> {
        self.0.provisionar(p)
    }
    fn criar_conta(&mut self, u: &str, s: &str) -> Result<(), ErroDriver> {
        self.0.criar_conta(u, s)
    }
    fn enderecos(&self) -> Result<Enderecos, ErroDriver> {
        self.0.enderecos()
    }
    fn ler_disco(&mut self) -> Result<AnuncioDisco, ErroDriver> {
        self.0.ler_disco()
    }
    fn coletar_logs(&self) -> Result<Vec<LinhaLog>, ErroDriver> {
        Ok(Vec::new())
    }
    fn desmontar(&mut self) -> Result<ProvaDesmontagem, ErroDriver> {
        self.0.desmontar()
    }
    fn capacidades(&self) -> &Capacidades {
        self.0.capacidades()
    }
}

#[test]
fn logs_vazios_reprovam_no_item_logs() {
    let mut d = LogsVazios(Base(DriverFalso::new()));
    let rel = executar_suite(&mut d, &pedido());
    assert!(rel.reprovados().any(|i| i == ITEM_LOGS));
}

struct DesmontaMasAceitaConta {
    base: Base,
    desmontado: bool,
}
impl Driver for DesmontaMasAceitaConta {
    fn provisionar(&mut self, p: &Pedido) -> Result<(), ErroDriver> {
        self.base.provisionar(p)
    }
    fn criar_conta(&mut self, u: &str, s: &str) -> Result<(), ErroDriver> {
        if self.desmontado {
            return Ok(()); // o defeito: conta aceita após desmontar
        }
        self.base.criar_conta(u, s)
    }
    fn enderecos(&self) -> Result<Enderecos, ErroDriver> {
        self.base.enderecos()
    }
    fn ler_disco(&mut self) -> Result<AnuncioDisco, ErroDriver> {
        self.base.ler_disco()
    }
    fn coletar_logs(&self) -> Result<Vec<LinhaLog>, ErroDriver> {
        self.base.coletar_logs()
    }
    fn desmontar(&mut self) -> Result<ProvaDesmontagem, ErroDriver> {
        let prova = self.base.desmontar()?;
        self.desmontado = true;
        Ok(prova)
    }
    fn capacidades(&self) -> &Capacidades {
        self.base.capacidades()
    }
}

#[test]
fn conta_aceita_apos_desmontar_reprova_no_item_desmontar() {
    let mut d = DesmontaMasAceitaConta {
        base: Base(DriverFalso::new()),
        desmontado: false,
    };
    let rel = executar_suite(&mut d, &pedido());
    assert!(rel.reprovados().any(|i| i == ITEM_DESMONTAR));
}
