//! Os escapados nomeados do ticket #28: os predicados
//! compostos de `rodada::contrato::executar_contrato`
//! sob dublês de um defeito só. Cada dublê quebra UMA
//! propriedade do contrato sobre o `DriverFalso` são;
//! o item correspondente tem que reprovar — sob o
//! mutante (`&&` virando `||`, fronteira trocada), ele
//! aprovaria.

use e2e_xmpp_federation::contrato::{
    ITEM_CAPACIDADES, ITEM_CRIAR_CONTA, ITEM_DESMONTAR, ITEM_DISCO, ITEM_ENDERECOS, ITEM_LOGS,
    ITEM_POS_DESMONTAGEM, ITEM_PROVISIONAR,
};
use e2e_xmpp_federation::driver::{
    AnuncioDisco, Capacidades, Driver, Enderecos, ErroDriver, LinhaLog, Pedido, ProvaDesmontagem,
};
use e2e_xmpp_federation::falso::DriverFalso;
use e2e_xmpp_federation::rodada::contrato::{executar_contrato, pedido_padrao};
use e2e_xmpp_federation::rodada::{Resultado, TrilhaResultado};

/// A delegação inteira ao falso são; cada dublê
/// sobrescreve um método só.
struct Base(DriverFalso);

impl Base {
    fn novo() -> Base {
        Base(DriverFalso::new())
    }
}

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

fn rodada(driver: Box<dyn Driver>, divergencia: Option<&'static str>) -> TrilhaResultado {
    executar_contrato(
        "contrato:duble",
        driver,
        &pedido_padrao(),
        divergencia,
        "dublê do falso",
    )
}

fn resultado<'a>(t: &'a TrilhaResultado, item: &str) -> &'a Resultado {
    &t.celula(item)
        .unwrap_or_else(|| panic!("sem célula do item {item}"))
        .resultado
}

fn assert_passa(t: &TrilhaResultado, item: &str) {
    assert!(
        matches!(resultado(t, item), Resultado::Passa),
        "item {item} devia passar: {:?}",
        resultado(t, item)
    );
}

fn assert_falha(t: &TrilhaResultado, item: &str) {
    assert!(
        matches!(resultado(t, item), Resultado::Falha(_)),
        "item {item} devia reprovar: {:?}",
        resultado(t, item)
    );
}

#[test]
fn falso_sao_passa_a_trilha_inteira() {
    let t = rodada(Box::new(Base::novo()), None);
    for item in [
        ITEM_CAPACIDADES,
        ITEM_PROVISIONAR,
        ITEM_ENDERECOS,
        ITEM_CRIAR_CONTA,
        ITEM_DISCO,
        ITEM_LOGS,
        ITEM_DESMONTAR,
        ITEM_POS_DESMONTAGEM,
    ] {
        assert_passa(&t, item);
    }
}

/// O segundo provisionar aceita em vez de recusar
/// com ERR_PROVISIONAMENTO: o item reprova pelo
/// segundo termo do `&&` — com `||` ele passaria.
struct SegundoProvisionarOk {
    base: Base,
    chamadas: usize,
}

impl Driver for SegundoProvisionarOk {
    fn provisionar(&mut self, pedido: &Pedido) -> Result<(), ErroDriver> {
        self.chamadas += 1;
        if self.chamadas > 1 {
            return Ok(());
        }
        self.base.provisionar(pedido)
    }
    fn criar_conta(&mut self, usuario: &str, senha: &str) -> Result<(), ErroDriver> {
        self.base.criar_conta(usuario, senha)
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
        self.base.desmontar()
    }
    fn capacidades(&self) -> &Capacidades {
        self.base.capacidades()
    }
}

#[test]
fn segundo_provisionar_que_aceita_reprova_o_item() {
    let t = rodada(
        Box::new(SegundoProvisionarOk {
            base: Base::novo(),
            chamadas: 0,
        }),
        None,
    );
    assert_passa(&t, ITEM_CAPACIDADES);
    assert_falha(&t, ITEM_PROVISIONAR);
}

/// O segundo provisionar recusa, mas com o código
/// errado (ERR_CONTA em vez de ERR_PROVISIONAMENTO).
struct SegundoProvisionarErroErrado {
    base: Base,
    chamadas: usize,
}

impl Driver for SegundoProvisionarErroErrado {
    fn provisionar(&mut self, pedido: &Pedido) -> Result<(), ErroDriver> {
        self.chamadas += 1;
        if self.chamadas > 1 {
            return Err(ErroDriver::Conta("código trocado pelo dublê".to_string()));
        }
        self.base.provisionar(pedido)
    }
    fn criar_conta(&mut self, usuario: &str, senha: &str) -> Result<(), ErroDriver> {
        self.base.criar_conta(usuario, senha)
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
        self.base.desmontar()
    }
    fn capacidades(&self) -> &Capacidades {
        self.base.capacidades()
    }
}

#[test]
fn segundo_provisionar_com_codigo_errado_reprova_o_item() {
    let t = rodada(
        Box::new(SegundoProvisionarErroErrado {
            base: Base::novo(),
            chamadas: 0,
        }),
        None,
    );
    assert_falha(&t, ITEM_PROVISIONAR);
}

/// Duplicar a conta aceita em vez de ERR_CONTA.
struct DuplicadaOk(Base);

impl Driver for DuplicadaOk {
    fn provisionar(&mut self, pedido: &Pedido) -> Result<(), ErroDriver> {
        self.0.provisionar(pedido)
    }
    fn criar_conta(&mut self, usuario: &str, senha: &str) -> Result<(), ErroDriver> {
        match self.0.criar_conta(usuario, senha) {
            Err(ErroDriver::Conta(_)) => Ok(()),
            r => r,
        }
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
fn duplicar_que_aceita_reprova_o_item_criar_conta() {
    let t = rodada(Box::new(DuplicadaOk(Base::novo())), None);
    assert_falha(&t, ITEM_CRIAR_CONTA);
}

/// A prova de desmontagem vem incompleta (portas
/// ainda ocupadas), com o resto são: o item reprova
/// pelo primeiro termo do `&&` — com `||` passaria
/// pelos outros dois.
struct ProvaIncompleta(Base);

impl Driver for ProvaIncompleta {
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
        self.0.desmontar()?;
        Ok(ProvaDesmontagem {
            processo_ausente: true,
            portas_livres: false,
            diretorio_removido: true,
        })
    }
    fn capacidades(&self) -> &Capacidades {
        self.0.capacidades()
    }
}

#[test]
fn prova_incompleta_reprova_o_item_desmontar() {
    let t = rodada(Box::new(ProvaIncompleta(Base::novo())), None);
    assert_falha(&t, ITEM_DESMONTAR);
}

/// Os endereços continuam respondendo depois da
/// desmontagem (a prova vem completa): o item
/// reprova pelo termo do meio do `&&`.
struct EnderecosPosVivos(Base);

impl Driver for EnderecosPosVivos {
    fn provisionar(&mut self, pedido: &Pedido) -> Result<(), ErroDriver> {
        self.0.provisionar(pedido)
    }
    fn criar_conta(&mut self, usuario: &str, senha: &str) -> Result<(), ErroDriver> {
        self.0.criar_conta(usuario, senha)
    }
    fn enderecos(&self) -> Result<Enderecos, ErroDriver> {
        self.0.enderecos().or_else(|_| {
            Ok(Enderecos {
                host: "127.0.0.1".to_string(),
                c2s_starttls: Some(5222),
                c2s_direct_tls: Some(5223),
                s2s_starttls: Some(5269),
                s2s_direct_tls: Some(5270),
                c2s_websocket: None,
            })
        })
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
fn enderecos_vivos_pos_desmontagem_reprovam_o_item() {
    let t = rodada(Box::new(EnderecosPosVivos(Base::novo())), None);
    assert_falha(&t, ITEM_DESMONTAR);
}

/// Todos os logs com o mesmo instante: a ordem
/// estrita reprova — com `<=` o item passaria.
struct InstantesIguais(Base);

impl Driver for InstantesIguais {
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
        self.0.coletar_logs().map(|l| {
            l.into_iter()
                .map(|mut linha| {
                    linha.instante = 7;
                    linha
                })
                .collect()
        })
    }
    fn desmontar(&mut self) -> Result<ProvaDesmontagem, ErroDriver> {
        self.0.desmontar()
    }
    fn capacidades(&self) -> &Capacidades {
        self.0.capacidades()
    }
}

#[test]
fn instantes_iguais_reprovam_o_item_logs() {
    let t = rodada(Box::new(InstantesIguais(Base::novo())), None);
    assert_falha(&t, ITEM_LOGS);
}

/// O anúncio de disco sem o domínio, com ou sem
/// `identity`: sem divergência declarada é falha;
/// com divergência declarada e identity, é a célula
/// de divergência; sem identity, nem a divergência
/// salva.
struct DiscoSemDominio {
    base: Base,
    com_identity: bool,
}

impl Driver for DiscoSemDominio {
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
        let a = self.base.ler_disco()?;
        let info = if self.com_identity {
            "<query><identity category='server' type='im' name='outro.test'/></query>".to_string()
        } else {
            "<query><feature var='x'/></query>".to_string()
        };
        Ok(AnuncioDisco {
            info,
            items: a.items,
        })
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
fn disco_sem_dominio_sem_divergencia_e_falha() {
    let t = rodada(
        Box::new(DiscoSemDominio {
            base: Base::novo(),
            com_identity: true,
        }),
        None,
    );
    assert_falha(&t, ITEM_DISCO);
}

#[test]
fn disco_sem_dominio_com_divergencia_e_identity_e_divergencia() {
    let t = rodada(
        Box::new(DiscoSemDominio {
            base: Base::novo(),
            com_identity: true,
        }),
        Some("dono#999"),
    );
    assert!(
        matches!(
            resultado(&t, ITEM_DISCO),
            Resultado::Divergencia {
                ticket: "dono#999",
                ..
            }
        ),
        "{:?}",
        resultado(&t, ITEM_DISCO)
    );
}

#[test]
fn disco_sem_dominio_e_sem_identity_nem_divergencia_salva() {
    let t = rodada(
        Box::new(DiscoSemDominio {
            base: Base::novo(),
            com_identity: false,
        }),
        Some("dono#999"),
    );
    assert_falha(&t, ITEM_DISCO);
}

/// O manifesto do driver não é o do pedido.
struct CapacidadesDivergentes {
    base: Base,
    caps: Capacidades,
}

impl Driver for CapacidadesDivergentes {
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
        self.base.ler_disco()
    }
    fn coletar_logs(&self) -> Result<Vec<LinhaLog>, ErroDriver> {
        self.base.coletar_logs()
    }
    fn desmontar(&mut self) -> Result<ProvaDesmontagem, ErroDriver> {
        self.base.desmontar()
    }
    fn capacidades(&self) -> &Capacidades {
        &self.caps
    }
}

#[test]
fn capacidades_divergentes_reprovam_o_primeiro_item() {
    let t = rodada(
        Box::new(CapacidadesDivergentes {
            base: Base::novo(),
            caps: Capacidades::default(),
        }),
        None,
    );
    assert_falha(&t, ITEM_CAPACIDADES);
}

/// Endereços válidos, mas o host vazio: o item
/// reprova pelo primeiro termo do `&&` — com `||`
/// ele passaria pelos outros dois.
struct EnderecosSemHost(Base);

impl Driver for EnderecosSemHost {
    fn provisionar(&mut self, pedido: &Pedido) -> Result<(), ErroDriver> {
        self.0.provisionar(pedido)
    }
    fn criar_conta(&mut self, usuario: &str, senha: &str) -> Result<(), ErroDriver> {
        self.0.criar_conta(usuario, senha)
    }
    fn enderecos(&self) -> Result<Enderecos, ErroDriver> {
        let mut e = self.0.enderecos()?;
        e.host = String::new();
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
fn host_vazio_reprova_o_item_enderecos() {
    let t = rodada(Box::new(EnderecosSemHost(Base::novo())), None);
    assert_falha(&t, ITEM_ENDERECOS);
}

/// Falta a porta direta que o pedido exige
/// (direct_tls): `presentes` é falso, mas as portas
/// presentes são distintas — o item reprova pelo
/// termo do meio do `&&`; com `||` passaria.
struct EnderecosSemPortaDireta(Base);

impl Driver for EnderecosSemPortaDireta {
    fn provisionar(&mut self, pedido: &Pedido) -> Result<(), ErroDriver> {
        self.0.provisionar(pedido)
    }
    fn criar_conta(&mut self, usuario: &str, senha: &str) -> Result<(), ErroDriver> {
        self.0.criar_conta(usuario, senha)
    }
    fn enderecos(&self) -> Result<Enderecos, ErroDriver> {
        let mut e = self.0.enderecos()?;
        e.c2s_direct_tls = None;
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
fn porta_direta_ausente_reprova_o_item_enderecos() {
    let t = rodada(Box::new(EnderecosSemPortaDireta(Base::novo())), None);
    assert_falha(&t, ITEM_ENDERECOS);
}

/// A régua de repetição do disco (ticket #35) sob
/// três dublês: o predicado repete SÓ o erro de
/// código ERR_DISCO com "Timeout" no texto.
#[derive(Clone, Copy)]
enum ModoDisco {
    /// Erro de Timeout na primeira leitura, anúncio
    /// são na segunda: a repetição salva o item.
    TimeoutDepoisOk,
    /// Erro seco (sem Timeout) na primeira, anúncio
    /// são na segunda: sem repetição, o item reprova
    /// na primeira tentativa.
    SecoDepoisOk,
    /// Timeout sempre: esgota as tentativas e a
    /// falha relata o número delas.
    TimeoutSempre,
}

struct DiscoCondicional {
    base: Base,
    chamadas: usize,
    modo: ModoDisco,
}

impl Driver for DiscoCondicional {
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
        match self.modo {
            ModoDisco::TimeoutSempre => {
                Err(ErroDriver::Disco("Timeout esperando o anúncio".to_string()))
            }
            ModoDisco::TimeoutDepoisOk if self.chamadas == 1 => {
                Err(ErroDriver::Disco("Timeout esperando o anúncio".to_string()))
            }
            ModoDisco::SecoDepoisOk if self.chamadas == 1 => {
                Err(ErroDriver::Disco("falha seca de leitura".to_string()))
            }
            _ => self.base.ler_disco(),
        }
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

fn rodada_disco(modo: ModoDisco) -> TrilhaResultado {
    rodada(
        Box::new(DiscoCondicional {
            base: Base::novo(),
            chamadas: 0,
            modo,
        }),
        None,
    )
}

#[test]
fn disco_com_timeout_repete_e_passa() {
    let t = rodada_disco(ModoDisco::TimeoutDepoisOk);
    assert_passa(&t, ITEM_DISCO);
}

#[test]
fn disco_com_erro_seco_nao_repete_e_reprova_na_primeira() {
    let t = rodada_disco(ModoDisco::SecoDepoisOk);
    assert_falha(&t, ITEM_DISCO);
    let r = format!("{:?}", resultado(&t, ITEM_DISCO));
    assert!(
        !r.contains("após"),
        "falha de primeira tentativa não relata repetições: {r}"
    );
}

#[test]
fn disco_com_timeout_sempre_esgota_e_relata_as_tentativas() {
    let t = rodada_disco(ModoDisco::TimeoutSempre);
    assert_falha(&t, ITEM_DISCO);
    let r = format!("{:?}", resultado(&t, ITEM_DISCO));
    assert!(
        r.contains("após"),
        "falha esgotada relata as tentativas: {r}"
    );
}
