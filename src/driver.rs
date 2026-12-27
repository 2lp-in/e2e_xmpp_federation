//! O contrato de driver da SPEC-001: a interface única que
//! todo sistema sob teste (servidor, cliente, bouncer)
//! implementa pra entrar na bancada. A norma é a SPEC-001;
//! o desenho de implementação mora em `docs/drivers.md`.

use std::fmt;

/// Cenário de certificado da instância provisionada.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CenarioCertificado {
    /// Folha emitida pela CA de bancada.
    CaBancada,
    /// Folha válida na CA de bancada, com EKU somente
    /// `serverAuth` — o certificado que os servidores reais
    /// apresentam (regressão do burburinho#50).
    EstiloLetsEncrypt,
    /// Autoassinado, fora da CA: o par sem certificado
    /// confiável.
    Autoassinado,
}

/// O manifesto declarado de um sistema sob teste: o que ele
/// suporta da coreografia. Item não declarado é item que a
/// rodada não cobra.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Capacidades {
    pub mam: bool,
    pub carbons: bool,
    pub stream_management: bool,
    pub dialback: bool,
    pub websocket: bool,
    pub direct_tls: bool,
    /// PEP (XEP-0163) sobre o pubsub pessoal: o
    /// Prosody da bancada liga o `mod_pep` só com a
    /// capacidade declarada (a lista de módulos dele
    /// é fechada); sem declaração, publish PEP é
    /// `service-unavailable` — medido no #57.
    pub pep: bool,
}

/// O pedido de provisionamento do runner pra um driver.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pedido {
    /// Domínio da instância, sempre sob `.test`.
    pub dominio: String,
    pub cenario: CenarioCertificado,
    pub capacidades: Capacidades,
}

/// Endereços da instância como a bancada os alcança na rede
/// selada. Transporte não oferecido é `None`, nunca zero.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Enderecos {
    pub host: String,
    pub c2s_starttls: Option<u16>,
    pub c2s_direct_tls: Option<u16>,
    pub s2s_starttls: Option<u16>,
    pub s2s_direct_tls: Option<u16>,
    /// A porta do WebSocket c2s (RFC 7395) sobre TLS,
    /// quando o manifesto declara a capacidade
    /// `websocket` (ticket #12): é a via dos clientes
    /// que só falam WebSocket, como o Cochicho.
    pub c2s_websocket: Option<u16>,
}

/// O anúncio cru de um sistema sob teste: XML do
/// `disco#info` e do `disco#items`, sem interpretação.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnuncioDisco {
    pub info: String,
    pub items: String,
}

/// Uma linha de log com o instante lógico da instância
/// (contador monotônico desde o provisionar).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinhaLog {
    pub instante: u64,
    pub texto: String,
}

/// A prova de desmontagem: três fatos conferidos, não
/// promessas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvaDesmontagem {
    pub processo_ausente: bool,
    pub portas_livres: bool,
    pub diretorio_removido: bool,
}

impl ProvaDesmontagem {
    pub fn completa(&self) -> bool {
        self.processo_ausente && self.portas_livres && self.diretorio_removido
    }
}

/// Os erros nomeados do contrato (SPEC-001). Cada variante
/// carrega a evidência em texto; o código é estável.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErroDriver {
    Provisionamento(String),
    PortaNaoAbriu(String),
    Conta(String),
    Endereco(String),
    Disco(String),
    LogIndisponivel(String),
    Desmontagem(String),
    CapacidadeNaoDeclarada(String),
}

impl ErroDriver {
    pub fn codigo(&self) -> &'static str {
        match self {
            ErroDriver::Provisionamento(_) => "ERR_PROVISIONAMENTO",
            ErroDriver::PortaNaoAbriu(_) => "ERR_PORTA_NAO_ABRIU",
            ErroDriver::Conta(_) => "ERR_CONTA",
            ErroDriver::Endereco(_) => "ERR_ENDERECO",
            ErroDriver::Disco(_) => "ERR_DISCO",
            ErroDriver::LogIndisponivel(_) => "ERR_LOG_INDISPONIVEL",
            ErroDriver::Desmontagem(_) => "ERR_DESMONTAGEM",
            ErroDriver::CapacidadeNaoDeclarada(_) => "ERR_CAPACIDADE_NAO_DECLARADA",
        }
    }

    pub fn evidencia(&self) -> &str {
        match self {
            ErroDriver::Provisionamento(e)
            | ErroDriver::PortaNaoAbriu(e)
            | ErroDriver::Conta(e)
            | ErroDriver::Endereco(e)
            | ErroDriver::Disco(e)
            | ErroDriver::LogIndisponivel(e)
            | ErroDriver::Desmontagem(e)
            | ErroDriver::CapacidadeNaoDeclarada(e) => e,
        }
    }
}

impl fmt::Display for ErroDriver {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.codigo(), self.evidencia())
    }
}

impl std::error::Error for ErroDriver {}

/// A trait do contrato. A máquina de estados da instância é
/// `NaoProvisionada → Provisionada → Desmontada`; operação
/// fora de ordem é erro nomeado, nunca no-op silencioso.
/// Exceção declarada: `coletar_logs` segue válido depois da
/// desmontagem — o pacote de auditoria se monta com os logs
/// da instância já desmontada.
pub trait Driver {
    fn provisionar(&mut self, pedido: &Pedido) -> Result<(), ErroDriver>;
    fn criar_conta(&mut self, usuario: &str, senha: &str) -> Result<(), ErroDriver>;
    fn enderecos(&self) -> Result<Enderecos, ErroDriver>;
    fn ler_disco(&mut self) -> Result<AnuncioDisco, ErroDriver>;
    fn coletar_logs(&self) -> Result<Vec<LinhaLog>, ErroDriver>;
    fn desmontar(&mut self) -> Result<ProvaDesmontagem, ErroDriver>;
    fn capacidades(&self) -> &Capacidades;
}
