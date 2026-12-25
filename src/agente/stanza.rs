//! Leitura de um stream XML de XMPP em elementos de primeiro
//! nível, sem DOM: o leitor separa abertura de stream,
//! elementos completos e o fecho, byte a byte, e o estado
//! sobrevive a um timeout no meio do elemento — quem lê com
//! prazo pode tentar de novo e continuar de onde parou.

use std::io::{BufReader, Read};

/// Um evento de primeiro nível do stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EventoXml {
    /// A abertura `<stream:stream ...>` (o texto bruto da tag).
    Abertura(String),
    /// Um elemento completo de primeiro nível, texto bruto.
    Elemento(String),
    /// O fecho `</stream:stream>`.
    FechoStream,
}

#[derive(Debug)]
pub enum ErroLeitura {
    /// Fim do stream (EOF): não vem mais nada.
    Fim,
    /// O prazo do socket estourou sem completar um evento; o
    /// estado do leitor está preservado pra próxima chamada.
    Timeout,
    Io(std::io::Error),
}

pub struct LeitorXml<R: Read> {
    inner: BufReader<R>,
    buf: Vec<u8>,
    profundidade: usize,
    em_tag: bool,
    tag: Vec<u8>,
    aspas: Option<u8>,
}

impl<R: Read> LeitorXml<R> {
    pub fn new(inner: R) -> Self {
        LeitorXml {
            inner: BufReader::new(inner),
            buf: Vec::new(),
            profundidade: 0,
            em_tag: false,
            tag: Vec::new(),
            aspas: None,
        }
    }

    /// Lê o próximo evento de primeiro nível.
    pub fn proximo(&mut self) -> Result<Option<EventoXml>, ErroLeitura> {
        loop {
            let mut b = [0u8; 1];
            match self.inner.read(&mut b) {
                Ok(0) => return Err(ErroLeitura::Fim),
                Ok(_) => {
                    if let Some(ev) = self.alimentar(b[0]) {
                        return Ok(Some(ev));
                    }
                }
                Err(e)
                    if e.kind() == std::io::ErrorKind::WouldBlock
                        || e.kind() == std::io::ErrorKind::TimedOut =>
                {
                    return Err(ErroLeitura::Timeout);
                }
                Err(e) => return Err(ErroLeitura::Io(e)),
            }
        }
    }

    fn tomar_buf(&mut self) -> String {
        let s = String::from_utf8_lossy(&self.buf).to_string();
        self.buf.clear();
        s
    }

    fn alimentar(&mut self, b: u8) -> Option<EventoXml> {
        if self.em_tag {
            self.buf.push(b);
            if let Some(q) = self.aspas {
                if b == q {
                    self.aspas = None;
                }
                self.tag.push(b);
                return None;
            }
            match b {
                b'\'' | b'"' => {
                    self.aspas = Some(b);
                    self.tag.push(b);
                }
                b'>' => {
                    self.em_tag = false;
                    return self.processar_tag();
                }
                _ => self.tag.push(b),
            }
            return None;
        }
        match b {
            b'<' => {
                self.em_tag = true;
                self.tag.clear();
                self.buf.push(b);
            }
            _ => {
                // Texto fora de elemento (profundidade 0) é ruído
                // de espaçamento: não entra no buffer.
                if self.profundidade > 0 {
                    self.buf.push(b);
                }
            }
        }
        None
    }

    fn processar_tag(&mut self) -> Option<EventoXml> {
        let tag = String::from_utf8_lossy(&self.tag).trim().to_string();
        if tag.starts_with('?') || tag.starts_with('!') {
            if self.profundidade == 0 {
                self.buf.clear();
            }
            return None;
        }
        let fecha = tag.starts_with('/');
        let auto = tag.ends_with('/');
        let nome = tag
            .trim_start_matches('/')
            .split([' ', '/'])
            .next()
            .unwrap_or("")
            .to_string();
        if self.profundidade == 0 {
            if !fecha && nome == "stream:stream" && !auto {
                return Some(EventoXml::Abertura(self.tomar_buf()));
            }
            if fecha && nome == "stream:stream" {
                self.buf.clear();
                return Some(EventoXml::FechoStream);
            }
            if fecha {
                // Fecho solto fora de elemento: descarta.
                self.buf.clear();
                return None;
            }
            if auto {
                return Some(EventoXml::Elemento(self.tomar_buf()));
            }
            self.profundidade = 1;
            return None;
        }
        if fecha {
            self.profundidade -= 1;
            if self.profundidade == 0 {
                return Some(EventoXml::Elemento(self.tomar_buf()));
            }
        } else if !auto {
            self.profundidade += 1;
        }
        None
    }
}

/// Extrai o valor de um atributo `nome='valor'` de um elemento.
pub fn atributo(xml: &str, nome: &str) -> Option<String> {
    for aspas in ['\'', '"'] {
        let padrao = format!("{nome}={aspas}");
        if let Some(i) = xml.find(&padrao) {
            let resto = &xml[i + padrao.len()..];
            if let Some(f) = resto.find(aspas) {
                return Some(resto[..f].to_string());
            }
        }
    }
    None
}

/// O conteúdo bruto entre `<tag>` e `</tag>` (primeira ocorrência).
pub fn corpo_tag(xml: &str, tag: &str) -> Option<String> {
    let abre = format!("<{tag}>");
    let fecha = format!("</{tag}>");
    let i = xml.find(&abre)? + abre.len();
    let f = xml[i..].find(&fecha)? + i;
    Some(xml[i..f].to_string())
}

/// Escapa texto pra caber num corpo de elemento XML.
pub fn escapar(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
