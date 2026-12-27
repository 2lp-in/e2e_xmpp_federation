//! O runner do instrumento (ticket #10): a coreografia
//! como biblioteca, a orquestração das trilhas e o
//! pacote de auditoria em matriz (trilhas × funções).
//! O desenho mora em `docs/runner.md`; a régua é a
//! SPEC-001 e a diretriz de matriz da Lumen
//! (2026-12-25).

pub mod c2s;
pub mod censo;
pub mod cochicho;
pub mod contrato;
pub mod federacao;
pub mod matriz;
pub mod muc;
pub mod s2s;

use crate::driver::{Driver, LinhaLog, Pedido};
use crate::falso::DriverFalso;
use std::path::{Path, PathBuf};

/// A via de uma função na matriz: a célula carrega a
/// via pra matriz consolidar c2s e s2s sem ambiguidade.
/// A trilha de contrato roda no driver, sem fio — a via
/// dela é o próprio contrato.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Via {
    C2s,
    S2s,
    Contrato,
}

impl Via {
    pub fn rotulo(&self) -> &'static str {
        match self {
            Via::C2s => "c2s",
            Via::S2s => "s2s",
            Via::Contrato => "contrato",
        }
    }
}

/// O resultado de uma função numa trilha.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resultado {
    Passa,
    Falha(String),
    /// Divergência conhecida, ticketada no repo dono do
    /// defeito, com a guarda que a mantém nomeada: não
    /// é verde, não é vermelho novo — é fato registrado.
    Divergencia {
        ticket: &'static str,
        detalhe: String,
    },
    /// A capacidade não está no manifesto declarado do
    /// driver: a rodada não cobra o que não foi
    /// anunciado, e registra a declaração.
    NaoSuportado(String),
    /// A especificação existe, mas a capacidade ainda
    /// não foi implementada no SUT. É um censo com a
    /// fonte da ausência, não uma falha medida no fio.
    SemImplementacao(String),
    /// A medição depende de uma entrega externa ainda
    /// não pousada. O ticket ou a pré-condição que falta
    /// fica registrado no detalhe.
    AguardandoSut(String),
    /// A função não pertence estruturalmente a esta
    /// trilha, por exemplo uma função s2s numa trilha
    /// c2s. Não é ausência de suporte.
    NaoSeAplica(String),
    /// A rodada parou antes (primeira falha) ou a
    /// função não foi alcançada.
    NaoExecutado,
}

impl Resultado {
    pub fn rotulo(&self) -> String {
        match self {
            Resultado::Passa => "passa".to_string(),
            Resultado::Falha(_) => "falha".to_string(),
            Resultado::Divergencia { ticket, .. } => {
                format!("divergência nomeada ({ticket})")
            }
            Resultado::NaoSuportado(_) => "não suportado (declarado)".to_string(),
            Resultado::SemImplementacao(_) => "sem implementação".to_string(),
            Resultado::AguardandoSut(_) => "aguardando SUT".to_string(),
            Resultado::NaoSeAplica(_) => "não se aplica".to_string(),
            Resultado::NaoExecutado => "não executado".to_string(),
        }
    }

    pub fn detalhe(&self) -> Option<&str> {
        match self {
            Resultado::Falha(e) => Some(e),
            Resultado::Divergencia { detalhe, .. } => Some(detalhe),
            Resultado::NaoSuportado(d) => Some(d),
            Resultado::SemImplementacao(d) => Some(d),
            Resultado::AguardandoSut(d) => Some(d),
            Resultado::NaoSeAplica(d) => Some(d),
            _ => None,
        }
    }
}

/// Uma célula da matriz: a função, a via e o resultado
/// (com a evidência quando passa — tentativa, caminho,
/// stanza — e sempre quando não passa).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Celula {
    pub funcao: &'static str,
    pub via: Via,
    pub resultado: Resultado,
    pub evidencia: String,
}

impl Celula {
    pub fn passa(funcao: &'static str, via: Via, evidencia: impl Into<String>) -> Self {
        Celula {
            funcao,
            via,
            resultado: Resultado::Passa,
            evidencia: evidencia.into(),
        }
    }

    pub fn falha(funcao: &'static str, via: Via, erro: impl Into<String>) -> Self {
        let e = erro.into();
        Celula {
            funcao,
            via,
            resultado: Resultado::Falha(e.clone()),
            evidencia: e,
        }
    }

    pub fn nao_executada(funcao: &'static str, via: Via) -> Self {
        Celula {
            funcao,
            via,
            resultado: Resultado::NaoExecutado,
            evidencia: String::new(),
        }
    }
}

/// O resultado de uma trilha inteira: as células na
/// ordem da coreografia, e os artefatos que o pacote
/// guarda (logs, disco cru, prova de desmontagem).
#[derive(Debug, Clone)]
pub struct TrilhaResultado {
    pub nome: String,
    /// O que rodou, em linguagem de pacote: nome e
    /// versão/commit do SUT.
    pub sut: String,
    pub celulas: Vec<Celula>,
    pub logs: Vec<LinhaLog>,
    pub disco: Option<String>,
    pub desmontagem: Option<String>,
}

impl TrilhaResultado {
    pub fn celula(&self, funcao: &str) -> Option<&Celula> {
        self.celulas.iter().find(|c| c.funcao == funcao)
    }

    pub fn tem_falha(&self) -> bool {
        self.celulas
            .iter()
            .any(|c| matches!(c.resultado, Resultado::Falha(_)))
    }

    pub fn primeira_falha(&self) -> Option<&'static str> {
        self.celulas
            .iter()
            .find(|c| matches!(c.resultado, Resultado::Falha(_)))
            .map(|c| c.funcao)
    }
}

/// A rodada: as trilhas executadas, na ordem pedida, e
/// a parada (trilha, função) quando a primeira falha
/// encerrou a rodada.
#[derive(Debug, Clone)]
pub struct Rodada {
    pub trilhas: Vec<TrilhaResultado>,
    pub parada: Option<(String, &'static str)>,
}

impl Rodada {
    pub fn tem_falha(&self) -> bool {
        self.parada.is_some() || self.trilhas.iter().any(|t| t.tem_falha())
    }

    pub fn codigo_saida(&self) -> i32 {
        if self.tem_falha() { 1 } else { 0 }
    }

    pub fn trilha(&self, nome: &str) -> Option<&TrilhaResultado> {
        self.trilhas.iter().find(|t| t.nome == nome)
    }
}

/// O teto da régua de repetição registrada (SPEC-001,
/// "Régua de repetição registrada (contenção)"): o
/// mesmo teto do C1 contra a corrida do burburinho#65 e
/// da retomada do C8.
pub const MAX_TENTATIVAS: u32 = 5;

/// Executa `tentativa` — que recebe o número da
/// tentativa, de 1 em diante — até o primeiro sucesso,
/// repetindo só quando `eh_prazo` reconhece no erro a
/// falha de prazo nomeada e o teto da régua não foi
/// atingido. Sucesso devolve o valor e o número de
/// tentativas; falha dura ou esgotamento devolvem o
/// último erro e o número de tentativas — quem chama
/// registra os dois na evidência, pra tentativa ficar
/// à mostra e a falha continuar visível (ticket #35).
pub fn com_repeticao<T, E>(
    eh_prazo: impl Fn(&E) -> bool,
    mut tentativa: impl FnMut(u32) -> Result<T, E>,
) -> Result<(T, u32), (E, u32)> {
    let mut n = 0;
    loop {
        n += 1;
        match tentativa(n) {
            Ok(v) => return Ok((v, n)),
            Err(e) if eh_prazo(&e) && n < MAX_TENTATIVAS => continue,
            Err(e) => return Err((e, n)),
        }
    }
}

/// Uma trilha pedida. As de contrato aceitam qualquer
/// driver (é a porta da demonstração com o falso e da
/// injeção de falha nos testes); as de coreografia são
/// as dos SUTs reais da bancada.
pub enum Trilha {
    ContratoFalso,
    Contrato {
        nome: String,
        driver: Box<dyn Driver>,
        pedido: Pedido,
        divergencia_disco: Option<&'static str>,
    },
    C2sProsody,
    C2sBurburinho,
    C2sEjabberd,
    C2sOpenfire,
    S2sProsody,
    S2sBurburinho,
    S2sEjabberd,
    S2sOpenfire,
    /// A federação SUT×SUT do #11: S1/S2/S3 entre
    /// Burburinho e Prosody.
    Federacao,
    /// A federação SUT×SUT com certificados estilo
    /// Let's Encrypt: o S4 do #11.
    FederacaoLe,
    /// O censo de ProtoXEPs do servidor (ticket #24):
    /// as linhas da primeira leva em `sem
    /// implementação`, sem execução no fio.
    CensoBurburinho,
    /// O censo de ProtoXEPs do cliente (ticket #24):
    /// as linhas em `aguardando SUT`, à espera do
    /// harness do Cochicho (#12).
    CensoCochicho,
    /// A trilha MUC (ticket #27; degrau inteiro no
    /// #56): MUC1–MUC8 medidos contra o Burburinho
    /// descartável no commit do degrau 4 completo.
    MucBurburinho,
    /// A trilha do Cochicho contra o Prosody
    /// descartável (ticket #12): a coreografia pelo
    /// transporte do próprio cliente, estágio R.
    CochichoProsody,
    /// Cochicho × Burburinho (ticket #12): sem
    /// transporte comum — estreia declarada.
    CochichoBurburinho,
    /// Cochicho via Sereno (ticket #12): as células
    /// aguardam o harness do bouncer (#13).
    CochichoViaSereno,
}

impl Trilha {
    pub fn nome(&self) -> String {
        match self {
            Trilha::ContratoFalso => "contrato:falso".to_string(),
            Trilha::Contrato { nome, .. } => nome.clone(),
            Trilha::C2sProsody => "c2s:prosody".to_string(),
            Trilha::C2sBurburinho => "c2s:burburinho".to_string(),
            Trilha::C2sEjabberd => "c2s:ejabberd".to_string(),
            Trilha::C2sOpenfire => "c2s:openfire".to_string(),
            Trilha::S2sProsody => "s2s:prosody".to_string(),
            Trilha::S2sBurburinho => "s2s:burburinho".to_string(),
            Trilha::S2sEjabberd => "s2s:ejabberd".to_string(),
            Trilha::S2sOpenfire => "s2s:openfire".to_string(),
            Trilha::Federacao => "s2s:federacao".to_string(),
            Trilha::FederacaoLe => "s2s:federacao-le".to_string(),
            Trilha::CensoBurburinho => "c2s:burburinho-protoxeps".to_string(),
            Trilha::CensoCochicho => "c2s:cochicho-protoxeps".to_string(),
            Trilha::MucBurburinho => "c2s:burburinho-muc".to_string(),
            Trilha::CochichoProsody => "c2s:cochicho×prosody".to_string(),
            Trilha::CochichoBurburinho => "c2s:cochicho×burburinho".to_string(),
            Trilha::CochichoViaSereno => "c2s:cochicho-via-sereno".to_string(),
        }
    }
}

/// O motor de passos de um roteiro: roda os passos na
/// ordem; na primeira falha, os restantes viram
/// `NaoExecutado` sem rodar. O estado é o do roteiro
/// (driver, agentes, sessões) — cada passo é um fecho
/// sobre ele.
pub struct Roteiro<S> {
    pub estado: S,
    pub celulas: Vec<Celula>,
    parou: bool,
}

impl<S> Roteiro<S> {
    pub fn novo(estado: S) -> Self {
        Roteiro {
            estado,
            celulas: Vec::new(),
            parou: false,
        }
    }

    /// Um passo comum: `Ok(evidência)` vira `Passa`,
    /// `Err(e)` vira `Falha` e para o roteiro.
    pub fn passo(
        &mut self,
        funcao: &'static str,
        via: Via,
        f: impl FnOnce(&mut S) -> Result<String, String>,
    ) {
        if self.parou {
            self.celulas.push(Celula::nao_executada(funcao, via));
            return;
        }
        match f(&mut self.estado) {
            Ok(ev) => self.celulas.push(Celula::passa(funcao, via, ev)),
            Err(e) => {
                self.celulas.push(Celula::falha(funcao, via, e));
                self.parou = true;
            }
        }
    }

    /// Um passo que pode devolver divergência nomeada:
    /// `Ok(resultado)` registra o resultado como veio
    /// (passa ou divergência); `Err(e)` é falha e para.
    pub fn passo_com_resultado(
        &mut self,
        funcao: &'static str,
        via: Via,
        f: impl FnOnce(&mut S) -> Result<(Resultado, String), String>,
    ) {
        if self.parou {
            self.celulas.push(Celula::nao_executada(funcao, via));
            return;
        }
        match f(&mut self.estado) {
            Ok((resultado, evidencia)) => self.celulas.push(Celula {
                funcao,
                via,
                resultado,
                evidencia,
            }),
            Err(e) => {
                self.celulas.push(Celula::falha(funcao, via, e));
                self.parou = true;
            }
        }
    }

    pub fn parou(&self) -> bool {
        self.parou
    }
}

/// Executa as trilhas na ordem pedida, consumindo a
/// seleção (a trilha de contrato carrega o driver dela).
/// Para na primeira trilha com falha: as seguintes nem
/// começam, e a parada fica registrada na rodada.
pub fn executar_rodada(trilhas: Vec<Trilha>) -> Rodada {
    let mut executadas = Vec::new();
    let mut parada = None;
    for trilha in trilhas {
        let resultado = match trilha {
            Trilha::ContratoFalso => contrato::executar_contrato(
                "contrato:falso",
                Box::new(DriverFalso::new()),
                &contrato::pedido_padrao(),
                None,
                "driver falso (referência do contrato, em memória)",
            ),
            Trilha::Contrato {
                nome,
                driver,
                pedido,
                divergencia_disco,
            } => contrato::executar_contrato(
                &nome,
                driver,
                &pedido,
                divergencia_disco,
                "driver sob medida",
            ),
            Trilha::C2sProsody => c2s::prosody(),
            Trilha::C2sBurburinho => c2s::burburinho(),
            Trilha::C2sEjabberd => c2s::ejabberd(),
            Trilha::C2sOpenfire => c2s::openfire(),
            Trilha::S2sProsody => s2s::prosody(),
            Trilha::S2sBurburinho => s2s::burburinho(),
            Trilha::S2sEjabberd => s2s::ejabberd(),
            Trilha::S2sOpenfire => s2s::openfire(),
            Trilha::Federacao => federacao::completa(),
            Trilha::FederacaoLe => federacao::le(),
            Trilha::CensoBurburinho => censo::censo_burburinho(),
            Trilha::CensoCochicho => censo::censo_cochicho(),
            Trilha::MucBurburinho => muc::burburinho_muc(),
            Trilha::CochichoProsody => cochicho::prosody(),
            Trilha::CochichoBurburinho => cochicho::burburinho(),
            Trilha::CochichoViaSereno => cochicho::via_sereno(),
        };
        if let Some(funcao) = resultado.primeira_falha() {
            parada = Some((resultado.nome.clone(), funcao));
            executadas.push(resultado);
            break;
        }
        executadas.push(resultado);
    }
    Rodada {
        trilhas: executadas,
        parada,
    }
}

/// A ordem canônica das funções na matriz: itens do
/// contrato, coreografia c2s, coreografia s2s.
const ORDEM_FUNCOES: &[&str] = &[
    "capacidades-declaradas",
    "provisionar",
    "enderecos",
    "criar-conta",
    "disco",
    "logs",
    "desmontar",
    "pos-desmontagem",
    "C1",
    "C2",
    "C3",
    "C4",
    "C5",
    "C6",
    "C7",
    "C8",
    "S1",
    "S2",
    "S3",
    "S4",
    "S5",
    "S6",
    "S7",
];

/// O placar em matriz: linhas = funções, colunas =
/// trilhas, célula = `via · resultado`.
pub fn placar_matriz(rodada: &Rodada) -> String {
    let mut s = String::new();
    s.push_str("| função |");
    for t in &rodada.trilhas {
        s.push_str(&format!(" {} |", t.nome));
    }
    s.push('\n');
    s.push_str("|---|");
    for _ in &rodada.trilhas {
        s.push_str("---|");
    }
    s.push('\n');
    // As linhas da matriz: as canônicas presentes e,
    // depois delas, as funções de outras famílias que
    // a rodada mediu ou censou (XEP, MUC e futuras),
    // na mesma ordem da consolidação.
    let mut funcoes: Vec<&str> = ORDEM_FUNCOES.to_vec();
    let mut extras: Vec<&str> = rodada
        .trilhas
        .iter()
        .flat_map(|t| t.celulas.iter().map(|c| c.funcao))
        .filter(|f| !ORDEM_FUNCOES.contains(f))
        .collect();
    extras.sort_by_key(|f| matriz::ordem_funcao(f));
    extras.dedup();
    funcoes.extend(extras);
    for funcao in funcoes {
        let presente = rodada.trilhas.iter().any(|t| t.celula(funcao).is_some());
        if !presente {
            continue;
        }
        s.push_str(&format!("| {funcao} |"));
        for t in &rodada.trilhas {
            match t.celula(funcao) {
                Some(c) => s.push_str(&format!(" {} · {} |", c.via.rotulo(), c.resultado.rotulo())),
                None => s.push_str(" — |"),
            }
        }
        s.push('\n');
    }
    s
}

/// Escreve o pacote de auditoria da rodada em
/// `<base>/<data>-<id>/` e devolve o caminho do pacote.
/// Sai também pra rodada vermelha: rodada sem pacote
/// não aconteceu.
pub fn escrever_pacote(
    rodada: &Rodada,
    base: &Path,
    data: &str,
    id: &str,
    comando: &str,
) -> std::io::Result<PathBuf> {
    let pacote = base.join(format!("{data}-{id}"));
    let artifacts = pacote.join("artifacts");
    std::fs::create_dir_all(&artifacts)?;

    // placar.md — a matriz e, por trilha, as evidências.
    let mut placar = String::new();
    placar.push_str(&format!("# Placar da rodada {data}-{id}\n\n"));
    placar.push_str(&placar_matriz(rodada));
    if let Some((trilha, funcao)) = &rodada.parada {
        placar.push_str(&format!(
            "\n**Rodada parada** na trilha `{trilha}`, função {funcao} (primeira falha). As trilhas seguintes não executaram.\n"
        ));
    }
    for t in &rodada.trilhas {
        placar.push_str(&format!("\n## Trilha {} — {}\n\n", t.nome, t.sut));
        for c in &t.celulas {
            placar.push_str(&format!(
                "- **{}** ({}): {}",
                c.funcao,
                c.via.rotulo(),
                c.resultado.rotulo()
            ));
            let detalhe = c.resultado.detalhe().unwrap_or(&c.evidencia);
            if !detalhe.is_empty() {
                placar.push_str(&format!(" — {detalhe}"));
            }
            placar.push('\n');
        }
    }
    std::fs::write(pacote.join("placar.md"), placar)?;

    // transcript.md — a narrativa da rodada.
    let mut transcript = String::new();
    transcript.push_str(&format!("# Transcript da rodada {data}-{id}\n\n"));
    transcript.push_str(&format!("Comando: `{comando}`\n\n"));
    transcript.push_str("Trilhas executadas:\n\n");
    for t in &rodada.trilhas {
        transcript.push_str(&format!("- `{}` — {}\n", t.nome, t.sut));
    }
    if let Some((trilha, funcao)) = &rodada.parada {
        transcript.push_str(&format!(
            "\nA rodada parou na trilha `{trilha}`, função {funcao}: primeira falha encerra a rodada, com tudo desmontado e o pacote gerado.\n"
        ));
    } else {
        transcript.push_str(
            "\nRodada completa: nenhuma falha. Divergências nomeadas, quando há, estão no placar com o ticket de cada uma.\n",
        );
    }
    std::fs::write(pacote.join("transcript.md"), transcript)?;

    // artifacts/<trilha>/ — logs, disco cru, desmontagem.
    for t in &rodada.trilhas {
        let dir = artifacts.join(t.nome.replace(':', "-"));
        std::fs::create_dir_all(&dir)?;
        let mut logs = String::new();
        for l in &t.logs {
            logs.push_str(&format!("{} {}\n", l.instante, l.texto));
        }
        std::fs::write(dir.join("logs.txt"), logs)?;
        if let Some(disco) = &t.disco {
            std::fs::write(dir.join("disco.xml"), disco)?;
        }
        if let Some(prova) = &t.desmontagem {
            std::fs::write(dir.join("desmontagem.txt"), prova)?;
        }
    }

    // A matriz consolidada é mantida no mesmo ato em
    // que um pacote nasce: ela mora ao lado do diretório
    // de sessões (`docs/matriz-consolidada.md` quando a
    // base é `docs/sessions`) e é regenerada dos pacotes
    // publicados, sem alterar nenhum deles.
    if let Some(pai) = base.parent() {
        matriz::consolidar_matriz(base, &pai.join("matriz-consolidada.md"))?;
    }
    Ok(pacote)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trilha(nome: &str, celulas: Vec<Celula>) -> TrilhaResultado {
        TrilhaResultado {
            nome: nome.to_string(),
            sut: "SUT de unidade".to_string(),
            celulas,
            logs: Vec::new(),
            disco: None,
            desmontagem: None,
        }
    }

    #[test]
    fn vias_tem_os_rotulos_da_matriz() {
        assert_eq!(Via::C2s.rotulo(), "c2s");
        assert_eq!(Via::S2s.rotulo(), "s2s");
        assert_eq!(Via::Contrato.rotulo(), "contrato");
    }

    #[test]
    fn resultado_tem_rotulo_por_variante() {
        assert_eq!(Resultado::Passa.rotulo(), "passa");
        assert_eq!(Resultado::Falha("x".into()).rotulo(), "falha");
        assert_eq!(
            Resultado::Divergencia {
                ticket: "dono#1",
                detalhe: "d".into()
            }
            .rotulo(),
            "divergência nomeada (dono#1)"
        );
        assert_eq!(
            Resultado::NaoSuportado("d".into()).rotulo(),
            "não suportado (declarado)"
        );
        assert_eq!(
            Resultado::SemImplementacao("d".into()).rotulo(),
            "sem implementação"
        );
        assert_eq!(
            Resultado::AguardandoSut("d".into()).rotulo(),
            "aguardando SUT"
        );
        assert_eq!(Resultado::NaoSeAplica("d".into()).rotulo(), "não se aplica");
        assert_eq!(Resultado::NaoExecutado.rotulo(), "não executado");
    }

    #[test]
    fn resultado_detalhe_so_nas_variantes_com_texto() {
        assert_eq!(Resultado::Falha("erro".into()).detalhe(), Some("erro"));
        assert_eq!(
            Resultado::Divergencia {
                ticket: "dono#1",
                detalhe: "det".into()
            }
            .detalhe(),
            Some("det")
        );
        assert_eq!(Resultado::NaoSuportado("n".into()).detalhe(), Some("n"));
        assert_eq!(Resultado::SemImplementacao("s".into()).detalhe(), Some("s"));
        assert_eq!(Resultado::AguardandoSut("a".into()).detalhe(), Some("a"));
        assert_eq!(Resultado::NaoSeAplica("x".into()).detalhe(), Some("x"));
        assert_eq!(Resultado::Passa.detalhe(), None);
        assert_eq!(Resultado::NaoExecutado.detalhe(), None);
    }

    #[test]
    fn trilhas_tem_os_nomes_de_pacote() {
        assert_eq!(Trilha::ContratoFalso.nome(), "contrato:falso");
        assert_eq!(Trilha::C2sProsody.nome(), "c2s:prosody");
        assert_eq!(Trilha::S2sBurburinho.nome(), "s2s:burburinho");
        assert_eq!(Trilha::Federacao.nome(), "s2s:federacao");
    }

    #[test]
    fn trilha_resultado_aponta_a_primeira_falha() {
        let limpa = trilha("c2s:x", vec![Celula::passa("C1", Via::C2s, "ev")]);
        assert!(!limpa.tem_falha());
        assert_eq!(limpa.primeira_falha(), None);
        let suja = trilha(
            "c2s:y",
            vec![
                Celula::passa("C1", Via::C2s, "ev"),
                Celula::falha("C5", Via::C2s, "boom"),
                Celula::falha("C6", Via::C2s, "boom 2"),
            ],
        );
        assert!(suja.tem_falha());
        assert_eq!(suja.primeira_falha(), Some("C5"));
    }

    #[test]
    fn rodada_falha_codigo_e_busca_de_trilha() {
        let limpa = Rodada {
            trilhas: vec![trilha("c2s:x", vec![Celula::passa("C1", Via::C2s, "ev")])],
            parada: None,
        };
        assert!(!limpa.tem_falha());
        assert_eq!(limpa.codigo_saida(), 0);
        let suja = Rodada {
            trilhas: vec![
                trilha("c2s:x", vec![Celula::passa("C1", Via::C2s, "ev")]),
                trilha("c2s:y", vec![Celula::falha("C5", Via::C2s, "boom")]),
            ],
            parada: None,
        };
        assert!(suja.tem_falha());
        assert_eq!(suja.codigo_saida(), 1);
        assert_eq!(suja.trilha("c2s:y").map(|t| t.nome.as_str()), Some("c2s:y"));
        assert!(suja.trilha("c2s:z").is_none());
        let parada = Rodada {
            trilhas: vec![trilha("c2s:x", vec![Celula::passa("C1", Via::C2s, "ev")])],
            parada: Some(("c2s:x".to_string(), "C5")),
        };
        assert!(parada.tem_falha(), "a parada registrada é falha da rodada");
        assert_eq!(parada.codigo_saida(), 1);
    }

    #[test]
    fn repeticao_para_no_teto_exato_e_so_no_prazo() {
        // Erro de prazo sempre: exatamente MAX_TENTATIVAS
        // tentativas — nem uma a mais (a fronteira é `<`).
        let r: Result<((), u32), (String, u32)> =
            com_repeticao(|e: &String| e == "prazo", |_| Err("prazo".to_string()));
        assert_eq!(r, Err(("prazo".to_string(), MAX_TENTATIVAS)));
        // Erro fora do prazo: uma tentativa só.
        let r: Result<((), u32), (String, u32)> =
            com_repeticao(|e: &String| e == "prazo", |_| Err("seco".to_string()));
        assert_eq!(r, Err(("seco".to_string(), 1)));
        // Sucesso na terceira: devolve o valor e o número.
        let r: Result<(u32, u32), (String, u32)> = com_repeticao(
            |e: &String| e == "prazo",
            |n| {
                if n < 3 {
                    Err("prazo".to_string())
                } else {
                    Ok(n * 10)
                }
            },
        );
        assert_eq!(r, Ok((30, 3)));
    }

    #[test]
    fn roteiro_para_na_primeira_falha_e_marca_o_resto() {
        let mut r = Roteiro::novo(());
        assert!(!r.parou());
        r.passo("C1", Via::C2s, |_| Ok("ev".to_string()));
        assert!(!r.parou());
        r.passo("C5", Via::C2s, |_| Err("boom".to_string()));
        assert!(r.parou());
        r.passo("C6", Via::C2s, |_| Ok("não roda".to_string()));
        assert_eq!(r.celulas.len(), 3);
        assert_eq!(r.celulas[2].resultado, Resultado::NaoExecutado);
    }

    #[test]
    fn pacote_escreve_o_detalhe_da_falha_no_placar() {
        // O detalhe da célula entra no placar do pacote
        // com o prefixo " — " SÓ quando não é vazio: a
        // guarda é a linha que o mutante sem `!` inverte.
        let rodada = Rodada {
            trilhas: vec![trilha(
                "c2s:x",
                vec![
                    Celula::falha("C5", Via::C2s, "boom detalhado"),
                    Celula::passa("C1", Via::C2s, ""),
                ],
            )],
            parada: None,
        };
        let base = std::env::temp_dir().join(format!("e2e-mod-pacote-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let pacote = escrever_pacote(&rodada, &base, "2026-12-27", "unidade", "teste")
            .expect("escreve o pacote");
        let placar = std::fs::read_to_string(pacote.join("placar.md")).expect("lê o placar");
        assert!(
            placar.contains("falha — boom detalhado"),
            "o detalhe da falha entra com o prefixo: {placar}"
        );
        assert!(
            !placar.contains("passa — \n") && !placar.contains("passa — "),
            "célula sem detalhe não ganha o prefixo: {placar}"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn placar_lista_presentes_canonicas_e_extras() {
        let rodada = Rodada {
            trilhas: vec![trilha(
                "c2s:x",
                vec![
                    Celula::passa("C1", Via::C2s, "ev"),
                    Celula::falha("MUC1", Via::C2s, "boom"),
                ],
            )],
            parada: None,
        };
        let p = placar_matriz(&rodada);
        assert!(p.contains("| função | c2s:x |"), "{p}");
        assert!(p.contains("| C1 |"), "{p}");
        assert!(
            p.contains("| MUC1 |"),
            "extra fora da ordem canônica entra: {p}"
        );
        assert!(p.contains("passa") && p.contains("falha"), "{p}");
        assert!(!p.contains("| C8 |"), "ausente não vira linha: {p}");
    }
}
