//! A matriz consolidada do ADENDO-001 (ticket #23):
//! uma leitura determinística dos pacotes publicados
//! em `docs/sessions/`. A consolidação nunca altera um
//! pacote; ela regenera `docs/matriz-consolidada.md`
//! com a visão atual e o histórico completo. Importar
//! o mesmo conjunto de pacotes duas vezes produz o
//! mesmo arquivo, sem duplicar entradas.

use super::{ORDEM_FUNCOES, Via};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Uma célula lida de um pacote de rodada, com a
/// proveniência necessária para entrar no histórico.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct EntradaMatriz {
    pub data: String,
    pub pacote: String,
    pub trilha: String,
    pub sut: String,
    pub funcao: String,
    pub via: Via,
    pub estado: String,
    pub detalhe: String,
}

fn erro_io(texto: impl Into<String>) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, texto.into())
}

fn data_do_pacote(nome: &str) -> String {
    // Os pacotes nascem como <AAAA-MM-DD>-<id>. Se um
    // nome antigo fugir dessa forma, ele continua
    // legível e a data fica declarada como desconhecida
    // em vez de inventada.
    let bytes = nome.as_bytes();
    if bytes.len() > 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes[10] == b'-'
        && bytes[..4].iter().all(u8::is_ascii_digit)
        && bytes[5..7].iter().all(u8::is_ascii_digit)
        && bytes[8..10].iter().all(u8::is_ascii_digit)
    {
        nome[..10].to_string()
    } else {
        "data não declarada".to_string()
    }
}

fn via_do_rotulo(rotulo: &str) -> Option<Via> {
    match rotulo {
        "c2s" => Some(Via::C2s),
        "s2s" => Some(Via::S2s),
        "contrato" => Some(Via::Contrato),
        _ => None,
    }
}

/// Lê um pacote de rodada e extrai as células dos
/// blocos por trilha de `placar.md`. O bloco por trilha
/// é a fonte da consolidação porque carrega SUT, via,
/// estado e evidência de cada função.
pub fn ler_pacote(pacote: &Path) -> std::io::Result<Vec<EntradaMatriz>> {
    let nome = pacote
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| erro_io("pacote sem nome legível"))?
        .to_string();
    let data = data_do_pacote(&nome);
    let texto = std::fs::read_to_string(pacote.join("placar.md"))?;
    let mut entradas = Vec::new();
    let mut trilha_atual: Option<(String, String)> = None;

    for linha in texto.lines() {
        if let Some(resto) = linha.strip_prefix("## Trilha ") {
            let (nome_trilha, sut) = resto
                .split_once(" — ")
                .ok_or_else(|| erro_io(format!("cabeçalho de trilha inválido: {linha}")))?;
            trilha_atual = Some((nome_trilha.trim().to_string(), sut.trim().to_string()));
            continue;
        }
        if linha.starts_with("## ") {
            trilha_atual = None;
            continue;
        }
        let Some((nome_trilha, sut)) = &trilha_atual else {
            continue;
        };
        let Some(resto) = linha.strip_prefix("- **") else {
            continue;
        };
        let Some((funcao, resto)) = resto.split_once("**") else {
            continue;
        };
        let Some(resto) = resto.strip_prefix(" (") else {
            continue;
        };
        let Some((via_txt, resto)) = resto.split_once("): ") else {
            continue;
        };
        let Some(via) = via_do_rotulo(via_txt) else {
            continue;
        };
        let (estado, detalhe) = match resto.split_once(" — ") {
            Some((estado, detalhe)) => (estado.trim().to_string(), detalhe.trim().to_string()),
            None => (resto.trim().to_string(), String::new()),
        };
        entradas.push(EntradaMatriz {
            data: data.clone(),
            pacote: nome.clone(),
            trilha: nome_trilha.clone(),
            sut: sut.clone(),
            funcao: funcao.trim().to_string(),
            via,
            estado,
            detalhe,
        });
    }
    Ok(entradas)
}

fn escapar(texto: &str) -> String {
    texto.replace('|', "\\|").replace(['\r', '\n'], " ")
}

pub(super) fn ordem_funcao(funcao: &str) -> (usize, String) {
    if let Some(pos) = ORDEM_FUNCOES.iter().position(|f| *f == funcao) {
        return (pos, String::new());
    }
    // Funções novas (MUC, XEP e outras famílias) ficam
    // depois da coreografia canônica, em ordem estável.
    (ORDEM_FUNCOES.len(), funcao.to_string())
}

fn celula_atual(entrada: &EntradaMatriz) -> String {
    let mut texto = format!(
        "{} · {} · [pacote](sessions/{}/placar.md)",
        entrada.estado, entrada.data, entrada.pacote
    );
    // Para os censos, o detalhe é a fonte ou a espera
    // nomeada e faz parte da leitura pública da célula.
    if (entrada.estado == "sem implementação" || entrada.estado == "aguardando SUT")
        && !entrada.detalhe.is_empty()
    {
        texto.push_str(&format!(" · {}", escapar(&entrada.detalhe)));
    }
    texto
}

fn renderizar(entradas: &[EntradaMatriz]) -> String {
    let pacotes: BTreeSet<&str> = entradas.iter().map(|e| e.pacote.as_str()).collect();
    let trilhas_set: BTreeSet<&str> = entradas.iter().map(|e| e.trilha.as_str()).collect();
    let funcoes_set: BTreeSet<&str> = entradas.iter().map(|e| e.funcao.as_str()).collect();

    let mut trilhas: Vec<String> = Vec::new();
    for e in entradas {
        if !trilhas.contains(&e.trilha) {
            trilhas.push(e.trilha.clone());
        }
    }
    let mut funcoes: Vec<String> = funcoes_set.iter().map(|f| f.to_string()).collect();
    funcoes.sort_by_key(|f| ordem_funcao(f));

    let mut atual: BTreeMap<(String, String), &EntradaMatriz> = BTreeMap::new();
    for e in entradas {
        atual.insert((e.funcao.clone(), e.trilha.clone()), e);
    }
    let mut contagem_atual: BTreeMap<&str, usize> = BTreeMap::new();
    for e in atual.values() {
        *contagem_atual.entry(e.estado.as_str()).or_default() += 1;
    }

    let mut s = String::new();
    s.push_str("# Matriz consolidada de resultados\n\n");
    s.push_str(
        "Visão viva do instrumento, gerada pelo runner a partir dos pacotes publicados em `docs/sessions/`. Os pacotes são a prova e não são alterados pela consolidação.\n\n",
    );
    s.push_str("## Contagem\n\n");
    s.push_str(&format!(
        "- Pacotes lidos: {}\n- Trilhas: {}\n- Funções: {}\n- Células na visão atual: {}\n- Entradas no histórico: {}\n",
        pacotes.len(),
        trilhas_set.len(),
        funcoes_set.len(),
        atual.len(),
        entradas.len()
    ));
    for (estado, total) in &contagem_atual {
        s.push_str(&format!("- Visão atual — {estado}: {total}\n"));
    }

    s.push_str("\n## Visão atual\n\n");
    s.push_str("| função |");
    for t in &trilhas {
        s.push_str(&format!(" {} |", escapar(t)));
    }
    s.push('\n');
    s.push_str("|---|");
    for _ in &trilhas {
        s.push_str("---|");
    }
    s.push('\n');
    for funcao in &funcoes {
        s.push_str(&format!("| {} |", escapar(funcao)));
        for trilha in &trilhas {
            match atual.get(&(funcao.clone(), trilha.clone())) {
                Some(e) => s.push_str(&format!(" {} |", celula_atual(e))),
                None => s.push_str(" — |"),
            }
        }
        s.push('\n');
    }

    s.push_str("\n## Histórico\n\n");
    s.push_str(
        "| data | pacote | função | trilha | SUT | via | estado | evidência |\n|---|---|---|---|---|---|---|---|\n",
    );
    for e in entradas {
        s.push_str(&format!(
            "| {} | [{}](sessions/{}/placar.md) | {} | {} | {} | {} | {} | {} |\n",
            escapar(&e.data),
            escapar(&e.pacote),
            escapar(&e.pacote),
            escapar(&e.funcao),
            escapar(&e.trilha),
            escapar(&e.sut),
            e.via.rotulo(),
            escapar(&e.estado),
            escapar(&e.detalhe),
        ));
    }
    s
}

/// Lê todos os pacotes publicados em `sessoes`, em
/// ordem de nome, e escreve a matriz consolidada em
/// `saida`. Devolve as entradas do histórico.
pub fn consolidar_matriz(sessoes: &Path, saida: &Path) -> std::io::Result<Vec<EntradaMatriz>> {
    let mut pacotes: Vec<PathBuf> = Vec::new();
    for item in std::fs::read_dir(sessoes)? {
        let item = item?;
        let caminho = item.path();
        if caminho.is_dir() && caminho.join("placar.md").is_file() {
            pacotes.push(caminho);
        }
    }
    pacotes.sort_by_key(|p| p.file_name().map(|n| n.to_os_string()));

    // A deduplicação torna a importação idempotente
    // até para células repetidas por acidente dentro
    // do mesmo placar, sem trocar a ordem em que os
    // pacotes e os blocos foram publicados.
    let mut vistas = BTreeSet::new();
    let mut entradas = Vec::new();
    for pacote in &pacotes {
        for entrada in ler_pacote(pacote)? {
            if vistas.insert(entrada.clone()) {
                entradas.push(entrada);
            }
        }
    }
    if let Some(pai) = saida.parent() {
        std::fs::create_dir_all(pai)?;
    }
    std::fs::write(saida, renderizar(&entradas))?;
    Ok(entradas)
}
