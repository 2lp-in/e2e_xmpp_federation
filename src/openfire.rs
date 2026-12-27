//! O driver do Openfire (ticket #8): o harness
//! descartável do servidor real pinado, implementando o
//! contrato do ticket #5. O desenho mora em
//! `docs/openfire.md`.
//!
//! A instância é um contêiner descartável por
//! provisionamento (molde do ticket #39). O setup é o
//! assistente web do próprio Openfire, dirigido por um
//! cliente HTTP mínimo deste módulo — a rota medida no
//! spike do ticket; as contas nascem pela página de
//! usuários do console, na mesma sessão.

use std::collections::HashSet;
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use rustls::pki_types::{CertificateDer, PrivateKeyDer};

use crate::driver::{
    AnuncioDisco, Capacidades, CenarioCertificado, Driver, Enderecos, ErroDriver, LinhaLog, Pedido,
    ProvaDesmontagem,
};
use crate::peer::Rede;
use crate::peer::VarianteCert;
use crate::peer::cert::{CaBancada, folha_autoassinada};

/// A versão pinada do artefato (pacote oficial da
/// Ignite Realtime). O provisionar confere a imagem
/// contra esta constante: a bancada roda o que está
/// registrado, não o que a máquina tiver um dia.
pub const VERSAO_OPENFIRE: &str = "5.1.2";

/// A versão pinada do JRE que o `.deb` não embute
/// (`openjdk-21-jre-headless` do Ubuntu 24.04): o
/// segundo rótulo conferido no provisionar.
pub const VERSAO_JRE: &str = "21.0.13.1+2-1~24.04.1";

/// O `JAVA_HOME` dentro da imagem: o caminho que o
/// pacote do JRE instala e que o `openfire.sh` pede
/// explícito.
const JAVA_HOME: &str = "/usr/lib/jvm/java-21-openjdk-amd64";

/// A senha dos depósitos de segurança da instância: é
/// a senha padrão que o Openfire espera pros depósitos
/// dele (`changeit`), e a instância é descartável em
/// loopback — o segredo não protege nada além do ciclo
/// de vida do contêiner.
const SENHA_DEPOSITOS: &str = "changeit";

/// A imagem do artefato pinado no storage local do
/// runtime: `localhost/e2e-openfire:<versão>`, construída
/// pela receita de `scripts/construir-imagens-bancada.sh`
/// do `.deb` pinado e da closure do JRE.
fn imagem_openfire() -> String {
    format!("localhost/e2e-openfire:{VERSAO_OPENFIRE}")
}

/// As versões do artefato e do JRE como a receita as
/// registrou: os rótulos `org.e2e.versao-pacote` e
/// `org.e2e.versao-jre` da imagem, gravados dos
/// metadados dos próprios `.deb` na construção. O
/// provisionar confere os dois contra os pinos e recusa
/// versão diferente: a bancada roda o que está
/// registrado, não o que a máquina tiver um dia.
fn conferir_imagem() -> Result<(), ErroDriver> {
    let imagem = imagem_openfire();
    for (rotulo, pino) in [
        ("org.e2e.versao-pacote", VERSAO_OPENFIRE),
        ("org.e2e.versao-jre", VERSAO_JRE),
    ] {
        match crate::conteiner::rotulo_imagem(&imagem, rotulo) {
            Ok(Some(v)) if v == pino => {}
            Ok(Some(v)) => {
                return Err(ErroDriver::Provisionamento(format!(
                    "rótulo {rotulo} da imagem do openfire é {v:?}, o pinado é {pino}"
                )));
            }
            Ok(None) => {
                return Err(ErroDriver::Provisionamento(format!(
                    "imagem do openfire não encontrada ou sem o rótulo {rotulo} ({imagem}); \
                     rode scripts/construir-imagens-bancada.sh"
                )));
            }
            Err(e) => {
                return Err(ErroDriver::Provisionamento(format!(
                    "conferindo a imagem do openfire: {e}"
                )));
            }
        }
    }
    Ok(())
}

const USUARIO_SERVICO: &str = "bancada";

static CONTADOR: AtomicU64 = AtomicU64::new(0);

/// De onde vem a CA que emite a folha do Openfire:
/// própria do driver, ou a `Rede` do peer — a segunda
/// forma é a que deixa a rodada s2s federar por
/// EXTERNAL com uma âncora só pros dois lados.
enum FonteCa {
    Propria(Box<CaBancada>),
    DaRede(Arc<Rede>),
}

impl FonteCa {
    fn der(&self) -> Vec<u8> {
        match self {
            FonteCa::Propria(ca) => ca.der.clone(),
            FonteCa::DaRede(rede) => rede.ca_der(),
        }
    }

    fn folha(
        &self,
        dominio: &str,
        cenario: CenarioCertificado,
    ) -> (Vec<CertificateDer<'static>>, PrivateKeyDer<'static>) {
        match (self, cenario) {
            (_, CenarioCertificado::Autoassinado) => folha_autoassinada(dominio),
            (FonteCa::Propria(ca), CenarioCertificado::CaBancada) => ca.folha(
                dominio,
                &[
                    rcgen::ExtendedKeyUsagePurpose::ServerAuth,
                    rcgen::ExtendedKeyUsagePurpose::ClientAuth,
                ],
            ),
            (FonteCa::Propria(ca), CenarioCertificado::EstiloLetsEncrypt) => {
                ca.folha(dominio, &[rcgen::ExtendedKeyUsagePurpose::ServerAuth])
            }
            (FonteCa::DaRede(rede), CenarioCertificado::CaBancada) => {
                rede.folha(dominio, VarianteCert::Completo)
            }
            (FonteCa::DaRede(rede), CenarioCertificado::EstiloLetsEncrypt) => {
                rede.folha(dominio, VarianteCert::EstiloLetsEncrypt)
            }
        }
    }
}

// ————————————————————————————————————————————————————
// O cliente HTTP mínimo do console: HTTP/1.1 sobre
// TcpStream, cookies de sessão, redirecionamentos e
// formulários urlencoded. O repo não tem dependência
// HTTP e o console é o único consumidor — o cliente é
// do tamanho do console, nem um byte a mais.
// ————————————————————————————————————————————————————

/// Codifica um valor pra formulário
/// `application/x-www-form-urlencoded`: o que não é
/// alfanumérico nem `-._~` vira `%XX`, e o espaço vira
/// `+` — a forma que os JSPs do console esperam.
fn url_codificar(valor: &str) -> String {
    let mut s = String::new();
    for b in valor.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                s.push(b as char)
            }
            b' ' => s.push('+'),
            _ => s.push_str(&format!("%{b:02X}")),
        }
    }
    s
}

fn codificar_form(campos: &[(String, String)]) -> String {
    campos
        .iter()
        .map(|(k, v)| format!("{}={}", url_codificar(k), url_codificar(v)))
        .collect::<Vec<_>>()
        .join("&")
}

/// Um atributo de uma tag HTML (`nome="valor"` ou
/// `nome='valor'`), ou `None` se a tag não o tem.
fn atributo_tag(tag: &str, nome: &str) -> Option<String> {
    for aspas in ['"', '\''] {
        let agulha = format!("{nome}={aspas}");
        if let Some(i) = tag.find(&agulha) {
            let resto = &tag[i + agulha.len()..];
            if let Some(f) = resto.find(aspas) {
                return Some(resto[..f].to_string());
            }
        }
    }
    None
}

/// Os `<input>` de um HTML como (nome, tipo, valor):
/// é deles que o cliente tira o `csrf` de cada página
/// e os campos ocultos que o login pede ecoados.
fn campos_input(html: &str) -> Vec<(String, String, Option<String>)> {
    let mut campos = Vec::new();
    let mut resto = html;
    while let Some(i) = resto.find("<input") {
        let tag = &resto[i..];
        let fim = tag.find('>').map(|f| f + 1).unwrap_or(tag.len());
        let tag = &tag[..fim];
        if let Some(nome) = atributo_tag(tag, "name") {
            let tipo = atributo_tag(tag, "type").unwrap_or_else(|| "text".to_string());
            let valor = atributo_tag(tag, "value");
            campos.push((nome, tipo, valor));
        }
        resto = &resto[i + 6..];
    }
    campos
}

/// O valor do campo nomeado no HTML (o `csrf` da
/// página), se ele estiver lá.
fn campo(html: &str, nome: &str) -> Option<String> {
    campos_input(html)
        .into_iter()
        .find(|(n, _, _)| n == nome)
        .and_then(|(_, _, v)| v)
}

/// Os campos ocultos de um formulário, pra ecoar no
/// POST como o navegador faria (o login do console
/// cobra `url`, `login` e `csrf` de volta).
fn campos_ocultos(html: &str) -> Vec<(String, String)> {
    campos_input(html)
        .into_iter()
        .filter(|(_, tipo, valor)| tipo == "hidden" && valor.is_some())
        .map(|(nome, _, valor)| (nome, valor.expect("filtrado")))
        .collect()
}

/// Decodifica um corpo `chunked` (a forma que o Jetty
/// do console responde quando não declara o tamanho).
fn deschuncar(bruto: &[u8]) -> Vec<u8> {
    let mut saida = Vec::new();
    let mut resto = bruto;
    loop {
        let Some(fim_linha) = achar(resto, b"\r\n") else {
            return saida;
        };
        let tamanho = std::str::from_utf8(&resto[..fim_linha])
            .ok()
            .and_then(|t| usize::from_str_radix(t.trim(), 16).ok())
            .unwrap_or(0);
        let inicio = fim_linha + 2;
        if tamanho == 0 || resto.len() < inicio + tamanho {
            return saida;
        }
        saida.extend_from_slice(&resto[inicio..inicio + tamanho]);
        let proximo = inicio + tamanho + 2;
        if resto.len() < proximo {
            return saida;
        }
        resto = &resto[proximo..];
    }
}

fn achar(haystack: &[u8], agulha: &[u8]) -> Option<usize> {
    haystack
        .windows(agulha.len())
        .position(|janela| janela == agulha)
}

/// Uma resposta do console, com a URL final depois dos
/// redirecionamentos — é ela que diz onde o assistente
/// parou (`setup-finished.jsp`) e se a criação de conta
/// deu `success=true`.
struct RespostaHttp {
    status: u16,
    url: String,
    corpo: String,
}

/// O cliente do console de administração: uma sessão
/// (cookies) contra a porta de administração sorteada
/// da instância.
struct ClienteHttp {
    porta: u16,
    cookies: Vec<(String, String)>,
}

impl ClienteHttp {
    fn novo(porta: u16) -> ClienteHttp {
        ClienteHttp {
            porta,
            cookies: Vec::new(),
        }
    }

    fn get(&mut self, caminho: &str) -> Result<RespostaHttp, String> {
        self.pedir("GET", caminho, None)
    }

    fn get_form(
        &mut self,
        caminho: &str,
        campos: &[(String, String)],
    ) -> Result<RespostaHttp, String> {
        let url = format!("{caminho}?{}", codificar_form(campos));
        self.pedir("GET", &url, None)
    }

    fn post_form(
        &mut self,
        caminho: &str,
        campos: &[(String, String)],
    ) -> Result<RespostaHttp, String> {
        self.pedir("POST", caminho, Some(&codificar_form(campos)))
    }

    /// Um pedido com os redirecionamentos seguidos (o
    /// console redireciona entre as telas do assistente
    /// e pro login quando não há sessão): 301/302/303
    /// viram GET, como no navegador.
    fn pedir(
        &mut self,
        metodo: &str,
        caminho: &str,
        corpo_form: Option<&str>,
    ) -> Result<RespostaHttp, String> {
        let mut metodo = metodo.to_string();
        let mut caminho = caminho.to_string();
        let mut corpo_form = corpo_form.map(|c| c.to_string());
        for _ in 0..10 {
            let r = self.pedir_uma_vez(&metodo, &caminho, corpo_form.as_deref())?;
            if matches!(r.status, 301..=303)
                && let Some(destino) = r.cabecalho("location")
            {
                caminho = caminho_da_url(&destino, self.porta);
                metodo = "GET".to_string();
                corpo_form = None;
                continue;
            }
            return Ok(RespostaHttp {
                status: r.status,
                url: caminho,
                corpo: r.corpo,
            });
        }
        Err("redirecionamentos demais no console".to_string())
    }

    fn pedir_uma_vez(
        &mut self,
        metodo: &str,
        caminho: &str,
        corpo_form: Option<&str>,
    ) -> Result<RespostaBruta, String> {
        let mut fluxo = TcpStream::connect(("127.0.0.1", self.porta))
            .map_err(|e| format!("console na porta {}: {e}", self.porta))?;
        fluxo
            .set_read_timeout(Some(Duration::from_secs(30)))
            .map_err(|e| format!("prazo de leitura do console: {e}"))?;
        let mut pedido = format!(
            "{metodo} {caminho} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n",
            self.porta
        );
        if !self.cookies.is_empty() {
            let biscoitos = self
                .cookies
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join("; ");
            pedido.push_str(&format!("Cookie: {biscoitos}\r\n"));
        }
        if let Some(corpo) = corpo_form {
            pedido.push_str("Content-Type: application/x-www-form-urlencoded\r\n");
            pedido.push_str(&format!("Content-Length: {}\r\n", corpo.len()));
            pedido.push_str("\r\n");
            pedido.push_str(corpo);
        } else {
            pedido.push_str("\r\n");
        }
        fluxo
            .write_all(pedido.as_bytes())
            .map_err(|e| format!("escrever no console: {e}"))?;
        let mut bruto = Vec::new();
        fluxo
            .read_to_end(&mut bruto)
            .map_err(|e| format!("ler do console: {e}"))?;
        let resposta = RespostaBruta::de_bytes(&bruto)?;
        for (nome, valor) in &resposta.cabecalhos {
            if nome.eq_ignore_ascii_case("set-cookie") {
                let par = valor.split(';').next().unwrap_or("");
                if let Some((k, v)) = par.split_once('=') {
                    let k = k.trim().to_string();
                    self.cookies.retain(|(ck, _)| *ck != k);
                    self.cookies.push((k, v.trim().to_string()));
                }
            }
        }
        Ok(resposta)
    }
}

/// O caminho (com a query) de uma URL de
/// redirecionamento, absoluta ou relativa à raiz.
fn caminho_da_url(url: &str, porta: u16) -> String {
    if let Some(i) = url.find("://") {
        let resto = &url[i + 3..];
        match resto.find('/') {
            Some(j) => resto[j..].to_string(),
            None => "/".to_string(),
        }
    } else if url.starts_with('/') {
        url.to_string()
    } else {
        let _ = porta;
        format!("/{url}")
    }
}

struct RespostaBruta {
    status: u16,
    cabecalhos: Vec<(String, String)>,
    corpo: String,
}

impl RespostaBruta {
    fn de_bytes(bruto: &[u8]) -> Result<RespostaBruta, String> {
        let Some(i) = achar(bruto, b"\r\n\r\n") else {
            return Err("resposta do console sem cabeçalho completo".to_string());
        };
        let cabeca = String::from_utf8_lossy(&bruto[..i]).to_string();
        let mut linhas = cabeca.lines();
        let status = linhas
            .next()
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|s| s.parse::<u16>().ok())
            .ok_or("linha de status do console ilegível")?;
        let cabecalhos: Vec<(String, String)> = linhas
            .filter_map(|l| {
                l.split_once(':')
                    .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
            })
            .collect();
        let corpo_bruto = &bruto[i + 4..];
        let corpo = if cabecalhos
            .iter()
            .any(|(k, v)| k.eq_ignore_ascii_case("transfer-encoding") && v.contains("chunked"))
        {
            String::from_utf8_lossy(&deschuncar(corpo_bruto)).to_string()
        } else {
            String::from_utf8_lossy(corpo_bruto).to_string()
        };
        Ok(RespostaBruta {
            status,
            cabecalhos,
            corpo,
        })
    }

    fn cabecalho(&self, nome: &str) -> Option<String> {
        self.cabecalhos
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(nome))
            .map(|(_, v)| v.clone())
    }
}

fn form(pares: &[(&str, &str)]) -> Vec<(String, String)> {
    pares
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

/// O assistente de primeira execução, dirigido por
/// HTTP: os cinco passos medidos no spike do ticket
/// (comentário 27850 e a medição que o destravou), com
/// o `csrf` da página anterior a cada passo. Nem toda
/// página renderiza o campo — a de perfil não tem
/// `csrf` nenhum, medido nas duas rotas (spike e
/// driver) — então o token é "o da página, se houver":
/// onde ele existe, vai o valor fresco; onde não
/// existe, vai vazio e o assistente avança igual.
fn executar_setup(
    http: &mut ClienteHttp,
    dominio: &str,
    porta_admin: u16,
    porta_admin_segura: u16,
    senha_admin: &str,
) -> Result<(), String> {
    // 1. A língua: o formulário é GET e o botão é `save`.
    let r = http.get("/setup/index.jsp")?;
    let csrf = campo(&r.corpo, "csrf").unwrap_or_default();
    let r = http.get_form(
        "/setup/index.jsp",
        &form(&[("localeCode", "en"), ("csrf", &csrf), ("save", "Continue")]),
    )?;
    // 2. O host: domínio, fqdn e as portas do console.
    let csrf = campo(&r.corpo, "csrf").unwrap_or_default();
    let pa = porta_admin.to_string();
    let pas = porta_admin_segura.to_string();
    let r = http.post_form(
        "/setup/setup-host-settings.jsp",
        &form(&[
            ("domain", dominio),
            ("fqdn", dominio),
            ("embeddedPort", &pa),
            ("securePort", &pas),
            ("encryptionAlgorithm", "Blowfish"),
            ("csrf", &csrf),
            ("continue", "Continue"),
        ]),
    )?;
    // 3. O banco embarcado: formulário GET.
    let csrf = campo(&r.corpo, "csrf").unwrap_or_default();
    let r = http.get_form(
        "/setup/setup-datasource-settings.jsp",
        &form(&[
            ("mode", "embedded"),
            ("next", "true"),
            ("csrf", &csrf),
            ("continue", "Continue"),
        ]),
    )?;
    // 4. O perfil padrão.
    let csrf = campo(&r.corpo, "csrf").unwrap_or_default();
    let r = http.post_form(
        "/setup/setup-profile-settings.jsp",
        &form(&[
            ("mode", "default"),
            ("csrf", &csrf),
            ("continue", "Continue"),
        ]),
    )?;
    // 5. A conta admin: o campo `password` (a senha
    // atual, `admin` de fábrica) é hidden e sem ele o
    // POST não avança — medido no spike.
    let csrf = campo(&r.corpo, "csrf").unwrap_or_default();
    let email = format!("admin@{dominio}");
    let r = http.post_form(
        "/setup/setup-admin-settings.jsp",
        &form(&[
            ("password", "admin"),
            ("email", &email),
            ("newPassword", senha_admin),
            ("newPasswordConfirm", senha_admin),
            ("csrf", &csrf),
            ("continue", "Continue"),
        ]),
    )?;
    if r.url.contains("setup-finished") || r.corpo.contains("Setup Complete") {
        Ok(())
    } else {
        Err(format!(
            "setup não terminou: parou em {} (status {})",
            r.url, r.status
        ))
    }
}

/// O login no console com a sessão do cliente: ecoa os
/// campos ocultos do formulário e confere a página
/// interna servida — sem sessão válida, o `index.jsp`
/// redireciona pro login e o corpo é o do formulário.
fn entrar_console(http: &mut ClienteHttp, senha: &str) -> Result<(), String> {
    let r = http.get("/login.jsp")?;
    let mut campos = campos_ocultos(&r.corpo);
    campos.push(("username".to_string(), "admin".to_string()));
    campos.push(("password".to_string(), senha.to_string()));
    http.post_form("/login.jsp", &campos)?;
    let r = http.get("/index.jsp")?;
    if r.corpo.contains("Server Settings") {
        Ok(())
    } else {
        Err("login no console não abriu a página interna".to_string())
    }
}

/// Cria uma conta pela página de usuários do console,
/// na sessão já aberta. Devolve `Ok(true)` se a conta
/// nasceu, `Ok(false)` se o console respondeu que ela
/// já existe — quem traduz pra `ERR_CONTA` é o driver.
fn criar_conta_console(http: &mut ClienteHttp, usuario: &str, senha: &str) -> Result<bool, String> {
    let r = http.get("/user-create.jsp")?;
    let csrf = campo(&r.corpo, "csrf").unwrap_or_default();
    let r = http.get_form(
        "/user-create.jsp",
        &form(&[
            ("csrf", &csrf),
            ("username", usuario),
            ("name", ""),
            ("email", ""),
            ("password", senha),
            ("passwordConfirm", senha),
            ("create", "Create User"),
        ]),
    )?;
    if r.url.contains("success=true") {
        Ok(true)
    } else if r.corpo.contains("already exists") {
        Ok(false)
    } else {
        Err(format!(
            "criar conta {usuario}: resposta inesperada do console (parou em {})",
            r.url
        ))
    }
}

// ————————————————————————————————————————————————————
// A instância e o driver.
// ————————————————————————————————————————————————————

struct Instancia {
    dir: PathBuf,
    log: PathBuf,
    container: String,
    dominio: String,
    enderecos: Enderecos,
    porta_admin: u16,
    porta_admin_segura: u16,
    senha_admin: String,
    senha_servico: String,
    http: ClienteHttp,
    contas: HashSet<String>,
}

enum Estado {
    NaoProvisionada,
    Provisionada(Box<Instancia>),
    Desmontada,
}

pub struct OpenfireDriver {
    fonte: FonteCa,
    estado: Estado,
    caps: Capacidades,
    logs_guardados: Vec<LinhaLog>,
}

impl OpenfireDriver {
    pub fn novo() -> OpenfireDriver {
        OpenfireDriver {
            fonte: FonteCa::Propria(Box::new(CaBancada::nova())),
            estado: Estado::NaoProvisionada,
            caps: Capacidades::default(),
            logs_guardados: Vec::new(),
        }
    }

    pub fn da_rede(rede: &Arc<Rede>) -> OpenfireDriver {
        OpenfireDriver {
            fonte: FonteCa::DaRede(rede.clone()),
            estado: Estado::NaoProvisionada,
            caps: Capacidades::default(),
            logs_guardados: Vec::new(),
        }
    }

    pub fn ca_der(&self) -> Vec<u8> {
        self.fonte.der()
    }
}

impl Default for OpenfireDriver {
    fn default() -> Self {
        Self::novo()
    }
}

fn pem(rotulo: &str, der: &[u8]) -> String {
    use base64::Engine;
    let b64 = base64::engine::general_purpose::STANDARD.encode(der);
    let mut s = format!("-----BEGIN {rotulo}-----\n");
    for linha in b64.as_bytes().chunks(64) {
        s.push_str(std::str::from_utf8(linha).expect("base64 é ascii"));
        s.push('\n');
    }
    s.push_str(&format!("-----END {rotulo}-----\n"));
    s
}

fn porta_livre() -> Result<u16, ErroDriver> {
    let l = TcpListener::bind("127.0.0.1:0")
        .map_err(|e| ErroDriver::Provisionamento(format!("sortear porta: {e}")))?;
    Ok(l.local_addr()
        .map_err(|e| ErroDriver::Provisionamento(format!("porta sorteada: {e}")))?
        .port())
}

/// As montagens da instância: configuração, banco
/// embarcado e logs, um subdiretório por caminho —
/// **nunca** um diretório sobre `/var/lib/openfire`
/// inteiro: o plugin `admin` (o console inteiro) mora
/// desempacotado em `/var/lib/openfire/plugins/admin`
/// no pacote, e montar por cima dele apaga o console
/// (medido no spike; ver `docs/openfire.md`).
fn montagens(inst_dir: &Path) -> Vec<crate::conteiner::Montagem> {
    vec![
        crate::conteiner::Montagem {
            origem: inst_dir.join("conf"),
            destino: PathBuf::from("/etc/openfire"),
            somente_leitura: false,
        },
        crate::conteiner::Montagem {
            origem: inst_dir.join("db"),
            destino: PathBuf::from("/var/lib/openfire/embedded-db"),
            somente_leitura: false,
        },
        crate::conteiner::Montagem {
            origem: inst_dir.join("varlog"),
            destino: PathBuf::from("/var/log/openfire"),
            somente_leitura: false,
        },
    ]
}

/// O ambiente da instância e dos contêineres irmãos
/// dela: o `JAVA_HOME` que o `openfire.sh` pede
/// explícito e o `OPENFIRE_HOME` do pacote.
fn ambiente() -> Vec<(&'static str, PathBuf)> {
    vec![
        ("JAVA_HOME", PathBuf::from(JAVA_HOME)),
        ("OPENFIRE_HOME", PathBuf::from("/usr/share/openfire")),
    ]
}

fn ambiente_refs<'a>(ambiente: &'a [(&'static str, PathBuf)]) -> Vec<(&'a str, &'a Path)> {
    ambiente.iter().map(|(k, v)| (*k, v.as_path())).collect()
}

/// O `openfire.xml` da instância, puro: as portas
/// sorteadas como propriedades XML — a rota medida no
/// spike, com as portas padrão provadas apagadas e as
/// sorteadas provadas acesas. Os nomes das
/// propriedades foram lidos das classes do próprio
/// artefato pinado (`ConnectionSettings`).
fn texto_openfire_xml(portas: &[u16; 6]) -> String {
    let [pa, pas, c2s, c2s_tls, s2s, s2s_tls] = portas;
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <jive>\n\
         \x20   <adminConsole>\n\
         \x20       <port>{pa}</port>\n\
         \x20       <securePort>{pas}</securePort>\n\
         \x20   </adminConsole>\n\
         \x20   <locale>en</locale>\n\
         \x20   <xmpp>\n\
         \x20       <socket>\n\
         \x20           <plain><port>{c2s}</port></plain>\n\
         \x20           <ssl><port>{c2s_tls}</port></ssl>\n\
         \x20       </socket>\n\
         \x20       <server>\n\
         \x20           <socket>\n\
         \x20               <port>{s2s}</port>\n\
         \x20               <ssl><port>{s2s_tls}</port></ssl>\n\
         \x20           </socket>\n\
         \x20       </server>\n\
         \x20   </xmpp>\n\
         </jive>\n"
    )
}

/// O script do contêiner irmão que prepara a
/// configuração da instância, puro: semeia os arquivos
/// padrão do pacote no diretório de configuração e
/// constrói os três depósitos de segurança com a folha
/// e a CA da bancada — entrar no contêiner da instância
/// pediria `setns`, recusada pelo ambiente (#39). Os
/// formatos seguem os dos depósitos que o pacote
/// entrega, medidos pela magia dos arquivos: keystore
/// e client.truststore em JKS, truststore em PKCS12.
fn texto_preparo(dir: &Path, dominio: &str) -> String {
    let dir_s = dir.display();
    format!(
        "#!/bin/bash\n\
         set -e\n\
         CONF=\"{dir_s}/conf\"\n\
         CERTS=\"{dir_s}/certs\"\n\
         cp -a /etc/openfire/. \"$CONF\"/\n\
         rm -f \"$CONF/security/keystore\" \"$CONF/security/truststore\" \"$CONF/security/client.truststore\"\n\
         openssl pkcs12 -export -out \"$CERTS/folha.p12\" -inkey \"$CERTS/chave.pem\" -in \"$CERTS/folha.pem\" -certfile \"$CERTS/ca.pem\" -name \"{dominio}\" -passout pass:{SENHA_DEPOSITOS}\n\
         \"{JAVA_HOME}/bin/keytool\" -importkeystore -srckeystore \"$CERTS/folha.p12\" -srcstoretype PKCS12 -srcstorepass {SENHA_DEPOSITOS} -destkeystore \"$CONF/security/keystore\" -deststoretype JKS -deststorepass {SENHA_DEPOSITOS} -noprompt\n\
         \"{JAVA_HOME}/bin/keytool\" -importcert -alias bancada-ca -file \"$CERTS/ca.pem\" -keystore \"$CONF/security/truststore\" -storetype PKCS12 -storepass {SENHA_DEPOSITOS} -noprompt\n\
         \"{JAVA_HOME}/bin/keytool\" -importcert -alias bancada-ca -file \"$CERTS/ca.pem\" -keystore \"$CONF/security/client.truststore\" -storetype JKS -storepass {SENHA_DEPOSITOS} -noprompt\n"
    )
}

fn ler_logs_do_arquivo(log: &Path) -> Vec<LinhaLog> {
    let Ok(texto) = fs::read_to_string(log) else {
        return Vec::new();
    };
    texto
        .lines()
        .enumerate()
        .map(|(i, l)| LinhaLog {
            instante: (i + 1) as u64,
            texto: l.to_string(),
        })
        .collect()
}

fn rabo_do_log(log: &Path) -> String {
    let linhas = ler_logs_do_arquivo(log);
    linhas
        .iter()
        .rev()
        .take(5)
        .map(|l| l.texto.as_str())
        .collect::<Vec<_>>()
        .join(" | ")
}

impl Driver for OpenfireDriver {
    fn provisionar(&mut self, pedido: &Pedido) -> Result<(), ErroDriver> {
        if !matches!(self.estado, Estado::NaoProvisionada) {
            return Err(ErroDriver::Provisionamento(
                "instância já provisionada ou desmontada".to_string(),
            ));
        }
        if !pedido.dominio.ends_with(".test") {
            return Err(ErroDriver::Provisionamento(format!(
                "domínio fora de .test: {}",
                pedido.dominio
            )));
        }
        // O artefato pinado é conferido, não presumido:
        // as versões registradas nos rótulos da imagem,
        // gravadas dos metadados dos próprios pacotes na
        // construção.
        conferir_imagem()?;

        let n = CONTADOR.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("e2e-openfire-{}-{n}", std::process::id()));
        let resultado = self.subir_instancia(&dir, pedido);
        if let Err(e) = resultado {
            // Provisionamento que falhou não deixa instância
            // pela metade: a subida já derrubou o contêiner
            // dela; aqui some a árvore.
            let _ = fs::remove_dir_all(&dir);
            return Err(e);
        }
        Ok(())
    }

    fn criar_conta(&mut self, usuario: &str, senha: &str) -> Result<(), ErroDriver> {
        let inst = match &mut self.estado {
            Estado::Provisionada(i) => i,
            _ => {
                return Err(ErroDriver::Conta("instância não provisionada".to_string()));
            }
        };
        if inst.contas.contains(usuario) {
            return Err(ErroDriver::Conta(format!(
                "conta já existe: {usuario}@{}",
                inst.dominio
            )));
        }
        match criar_conta_console(&mut inst.http, usuario, senha) {
            Ok(true) => {
                inst.contas.insert(usuario.to_string());
                Ok(())
            }
            Ok(false) => Err(ErroDriver::Conta(format!(
                "conta já existe: {usuario}@{}",
                inst.dominio
            ))),
            Err(e) => {
                // A sessão do console pode ter caído entre
                // o provisionar e esta chamada: entra de
                // novo e tenta uma vez — sessão morta não
                // é conta recusada.
                let senha_admin = inst.senha_admin.clone();
                entrar_console(&mut inst.http, &senha_admin)
                    .map_err(|e2| ErroDriver::Conta(format!("{e}; reentrar no console: {e2}")))?;
                match criar_conta_console(&mut inst.http, usuario, senha) {
                    Ok(true) => {
                        inst.contas.insert(usuario.to_string());
                        Ok(())
                    }
                    Ok(false) => Err(ErroDriver::Conta(format!(
                        "conta já existe: {usuario}@{}",
                        inst.dominio
                    ))),
                    Err(e) => Err(ErroDriver::Conta(e)),
                }
            }
        }
    }

    fn enderecos(&self) -> Result<Enderecos, ErroDriver> {
        match &self.estado {
            Estado::Provisionada(i) => Ok(i.enderecos.clone()),
            _ => Err(ErroDriver::Endereco(
                "instância não provisionada".to_string(),
            )),
        }
    }

    fn ler_disco(&mut self) -> Result<AnuncioDisco, ErroDriver> {
        let (porta, dominio, senha, ca_der) = match &self.estado {
            Estado::Provisionada(i) => (
                i.enderecos
                    .c2s_starttls
                    .ok_or_else(|| ErroDriver::Disco("sem porta c2s na instância".to_string()))?,
                i.dominio.clone(),
                i.senha_servico.clone(),
                self.fonte.der(),
            ),
            _ => return Err(ErroDriver::Disco("instância não provisionada".to_string())),
        };
        crate::prosody::consultar_disco(porta, &dominio, &senha, &ca_der).map_err(ErroDriver::Disco)
    }

    fn coletar_logs(&self) -> Result<Vec<LinhaLog>, ErroDriver> {
        match &self.estado {
            Estado::Provisionada(i) => Ok(ler_logs_do_arquivo(&i.log)),
            Estado::Desmontada => Ok(self.logs_guardados.clone()),
            Estado::NaoProvisionada => Ok(Vec::new()),
        }
    }

    fn desmontar(&mut self) -> Result<ProvaDesmontagem, ErroDriver> {
        let inst = match std::mem::replace(&mut self.estado, Estado::Desmontada) {
            Estado::Provisionada(i) => i,
            outro => {
                self.estado = outro;
                return Err(ErroDriver::Desmontagem(
                    "instância não provisionada".to_string(),
                ));
            }
        };
        self.logs_guardados = ler_logs_do_arquivo(&inst.log);
        crate::conteiner::parar_remover(&inst.container);
        // O fato cobrado é o contêiner ausente, conferido
        // pelo runtime: se a própria conferência falhar,
        // a ausência não está provada e o fato é falso.
        let processo_ausente = matches!(crate::conteiner::existe(&inst.container), Ok(false));
        let portas = [
            inst.enderecos.c2s_starttls,
            inst.enderecos.c2s_direct_tls,
            inst.enderecos.s2s_starttls,
            inst.enderecos.s2s_direct_tls,
            inst.enderecos.c2s_websocket,
            Some(inst.porta_admin),
            Some(inst.porta_admin_segura),
        ];
        let portas_livres = portas
            .iter()
            .flatten()
            .all(|p| TcpStream::connect(("127.0.0.1", *p)).is_err());
        let _ = fs::remove_dir_all(&inst.dir);
        let diretorio_removido = !inst.dir.exists();
        Ok(ProvaDesmontagem {
            processo_ausente,
            portas_livres,
            diretorio_removido,
        })
    }

    fn capacidades(&self) -> &Capacidades {
        &self.caps
    }
}

impl OpenfireDriver {
    fn subir_instancia(&mut self, dir: &Path, pedido: &Pedido) -> Result<(), ErroDriver> {
        let conf = dir.join("conf");
        let certs = dir.join("certs");
        fs::create_dir_all(&conf)
            .and_then(|_| fs::create_dir_all(dir.join("db")))
            .and_then(|_| fs::create_dir_all(dir.join("varlog")))
            .and_then(|_| fs::create_dir_all(&certs))
            .map_err(|e| ErroDriver::Provisionamento(format!("criar diretório: {e}")))?;

        // A folha da CA da bancada e a CA, nos arquivos
        // que o script de preparo consome: a cadeia da
        // folha, a chave dela e a CA sozinha.
        let (cadeia, chave) = self.fonte.folha(&pedido.dominio, pedido.cenario);
        let mut folha_pem = String::new();
        for c in &cadeia {
            folha_pem.push_str(&pem("CERTIFICATE", c.as_ref()));
        }
        let ca_der = if pedido.cenario == CenarioCertificado::Autoassinado {
            cadeia[0].as_ref().to_vec()
        } else {
            self.fonte.der()
        };
        fs::write(certs.join("folha.pem"), &folha_pem)
            .and_then(|_| {
                fs::write(
                    certs.join("chave.pem"),
                    pem("PRIVATE KEY", chave.secret_der()),
                )
            })
            .and_then(|_| fs::write(certs.join("ca.pem"), pem("CERTIFICATE", &ca_der)))
            .map_err(|e| ErroDriver::Provisionamento(format!("certificados: {e}")))?;

        let mut portas_set = HashSet::new();
        while portas_set.len() < 6 {
            portas_set.insert(porta_livre()?);
        }
        let mut it = portas_set.into_iter();
        let portas: [u16; 6] = [
            it.next().unwrap(),
            it.next().unwrap(),
            it.next().unwrap(),
            it.next().unwrap(),
            it.next().unwrap(),
            it.next().unwrap(),
        ];
        let [
            p_admin,
            p_admin_segura,
            p_c2s,
            p_direta,
            p_s2s,
            p_s2s_direta,
        ] = portas;

        // O preparo roda num contêiner irmão descartável
        // com as ferramentas da própria imagem (keytool
        // do JRE, openssl do sistema base): semeia a
        // configuração padrão do pacote e constrói os
        // depósitos da instância.
        let preparo = dir.join("preparar.sh");
        fs::write(&preparo, texto_preparo(dir, &pedido.dominio))
            .map_err(|e| ErroDriver::Provisionamento(format!("script de preparo: {e}")))?;
        let amb = ambiente();
        crate::conteiner::executar_descartavel(
            &imagem_openfire(),
            &[crate::conteiner::Montagem {
                origem: dir.to_path_buf(),
                destino: dir.to_path_buf(),
                somente_leitura: false,
            }],
            &ambiente_refs(&amb),
            &["/bin/bash".to_string(), preparo.display().to_string()],
            None,
        )
        .map_err(ErroDriver::Provisionamento)?;

        // O openfire.xml da instância entra depois do
        // preparo: o preparo semeia o padrão do pacote, e
        // é este texto que vale — portas sorteadas como
        // propriedades XML.
        fs::write(conf.join("openfire.xml"), texto_openfire_xml(&portas))
            .map_err(|e| ErroDriver::Provisionamento(format!("openfire.xml: {e}")))?;

        // A instância sobe como contêiner, com o Openfire
        // em primeiro plano como processo principal.
        // Daqui em diante, qualquer erro derruba o
        // contêiner antes de voltar.
        let nome = format!(
            "e2e-openfire-{}-{}",
            std::process::id(),
            CONTADOR.load(Ordering::SeqCst)
        );
        crate::conteiner::subir_destacado(
            &nome,
            &imagem_openfire(),
            &montagens(dir),
            &ambiente_refs(&amb),
            &["/usr/share/openfire/bin/openfire.sh".to_string()],
        )
        .map_err(ErroDriver::Provisionamento)?;

        let log = dir.join("varlog").join("openfire.log");
        let mut http = ClienteHttp::novo(p_admin);
        // O console prova a subida: JVM e Jetty sobem
        // antes de qualquer porta XMPP (o assistente é a
        // primeira tela). O prazo cobre a contenção
        // medida nesta VM com a folga dos irmãos.
        let limite = Instant::now() + Duration::from_secs(300);
        loop {
            if http.get("/").is_ok() {
                break;
            }
            if Instant::now() > limite {
                crate::conteiner::parar_remover(&nome);
                return Err(ErroDriver::PortaNaoAbriu(format!(
                    "console na porta {p_admin} não respondeu; log: {}",
                    rabo_do_log(&log)
                )));
            }
            std::thread::sleep(Duration::from_millis(300));
        }

        let senha_admin = format!(
            "admin-{}-{}",
            std::process::id(),
            CONTADOR.load(Ordering::SeqCst)
        );
        if let Err(e) = executar_setup(
            &mut http,
            &pedido.dominio,
            p_admin,
            p_admin_segura,
            &senha_admin,
        ) {
            crate::conteiner::parar_remover(&nome);
            return Err(ErroDriver::Provisionamento(format!(
                "assistente de setup: {e}"
            )));
        }

        // Depois do setup, as portas XMPP sorteadas
        // abrem: a c2s é a prova de que o servidor virou
        // servidor.
        let limite = Instant::now() + Duration::from_secs(300);
        loop {
            if TcpStream::connect(("127.0.0.1", p_c2s)).is_ok() {
                break;
            }
            if Instant::now() > limite {
                crate::conteiner::parar_remover(&nome);
                return Err(ErroDriver::PortaNaoAbriu(format!(
                    "porta {p_c2s} não abriu; log: {}",
                    rabo_do_log(&log)
                )));
            }
            std::thread::sleep(Duration::from_millis(200));
        }

        // A sessão do console fica aberta na instância:
        // é por ela que as contas nascem. A senha que
        // vale é a do passo 5 do assistente (medido em
        // corrida limpa no spike); a de fábrica é o
        // recurso se a troca não tiver vigorado.
        if entrar_console(&mut http, &senha_admin).is_err() {
            entrar_console(&mut http, "admin").map_err(|e| {
                crate::conteiner::parar_remover(&nome);
                ErroDriver::Provisionamento(format!("login no console: {e}"))
            })?;
        }

        let senha_servico = format!(
            "bancada-{}-{}",
            std::process::id(),
            CONTADOR.load(Ordering::SeqCst)
        );
        match criar_conta_console(&mut http, USUARIO_SERVICO, &senha_servico) {
            Ok(true) => {}
            Ok(false) => {
                crate::conteiner::parar_remover(&nome);
                return Err(ErroDriver::Provisionamento(format!(
                    "a conta de serviço {USUARIO_SERVICO} já existia numa instância nova"
                )));
            }
            Err(e) => {
                crate::conteiner::parar_remover(&nome);
                return Err(ErroDriver::Provisionamento(e));
            }
        }

        let mut contas = HashSet::new();
        contas.insert(USUARIO_SERVICO.to_string());
        self.caps = pedido.capacidades.clone();
        self.estado = Estado::Provisionada(Box::new(Instancia {
            dir: dir.to_path_buf(),
            log,
            container: nome,
            dominio: pedido.dominio.clone(),
            enderecos: Enderecos {
                host: "127.0.0.1".to_string(),
                c2s_starttls: Some(p_c2s),
                c2s_direct_tls: Some(p_direta),
                s2s_starttls: Some(p_s2s),
                s2s_direct_tls: Some(p_s2s_direta),
                c2s_websocket: None,
            },
            porta_admin: p_admin,
            porta_admin_segura: p_admin_segura,
            senha_admin,
            senha_servico,
            http,
            contas,
        }));
        Ok(())
    }
}

#[cfg(test)]
mod testes {
    use super::{
        FonteCa, RespostaBruta, achar, ambiente, ambiente_refs, caminho_da_url, campo,
        campos_input, campos_ocultos, codificar_form, conferir_imagem, deschuncar, form,
        imagem_openfire, ler_logs_do_arquivo, montagens, pem, porta_livre, rabo_do_log,
        texto_openfire_xml, texto_preparo, url_codificar,
    };
    use crate::peer::cert::CaBancada;
    use std::path::{Path, PathBuf};

    /// A conferência da imagem fala com o runtime pela
    /// variável `E2E_PODMAN_BIN`: os testes apontam pra
    /// um runtime falso e restauram no fim, serializados
    /// pelo cadeado da crate (o ambiente é global ao
    /// processo) — o molde dos testes de imagem do
    /// Prosody.
    use crate::conteiner::CADEADO_TESTES as CADEADO;

    // SAFETY: serializados pelo CADEADO; cada caso
    // restaura o ambiente no fim.
    unsafe fn definir_podman(caminho: &Path) {
        unsafe { std::env::set_var("E2E_PODMAN_BIN", caminho) }
    }

    // SAFETY: idem `definir_podman`.
    unsafe fn limpar_podman() {
        unsafe { std::env::remove_var("E2E_PODMAN_BIN") }
    }

    fn podman_falso(corpo: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "e2e-openfire-img-{}-{}",
            std::process::id(),
            corpo.len()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir do falso");
        let bin = dir.join("podman-falso");
        std::fs::write(&bin, format!("#!/bin/sh\n{corpo}\n")).expect("falso");
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).expect("permissão");
        bin
    }

    #[test]
    fn conferir_imagem_aceita_os_rotulos_do_pino() {
        let _g = CADEADO.lock().expect("cadeado");
        let bin = podman_falso(
            "if [ \"$2\" = \"exists\" ]; then exit 0; fi\n\
             case \"$4\" in\n\
             *versao-pacote*) echo 5.1.2 ;;\n\
             *versao-jre*) echo 21.0.13.1+2-1~24.04.1 ;;\n\
             esac",
        );
        unsafe { definir_podman(&bin) };
        let r = conferir_imagem();
        unsafe { limpar_podman() };
        assert!(r.is_ok(), "rótulos do pino conferem: {r:?}");
    }

    #[test]
    fn conferir_imagem_recusa_versao_diferente() {
        let _g = CADEADO.lock().expect("cadeado");
        let bin = podman_falso(
            "if [ \"$2\" = \"exists\" ]; then exit 0; fi\n\
             case \"$4\" in\n\
             *versao-pacote*) echo 9.9.9 ;;\n\
             *versao-jre*) echo 21.0.13.1+2-1~24.04.1 ;;\n\
             esac",
        );
        unsafe { definir_podman(&bin) };
        let r = conferir_imagem();
        unsafe { limpar_podman() };
        let e = r.expect_err("versão diferente do pino é recusa");
        assert!(
            format!("{e:?}").contains("9.9.9"),
            "a evidência nomeia a versão achada: {e:?}"
        );
    }

    #[test]
    fn conferir_imagem_recusa_imagem_ausente() {
        let _g = CADEADO.lock().expect("cadeado");
        let bin = podman_falso("exit 1");
        unsafe { definir_podman(&bin) };
        let r = conferir_imagem();
        unsafe { limpar_podman() };
        assert!(r.is_err(), "sem imagem não há provisionamento: {r:?}");
    }

    #[test]
    fn imagem_do_pino_e_o_nome_registrado() {
        assert_eq!(imagem_openfire(), "localhost/e2e-openfire:5.1.2");
    }

    #[test]
    fn der_da_fonte_propria_e_o_der_da_ca() {
        let ca = CaBancada::nova();
        let esperado = ca.der.clone();
        let fonte = FonteCa::Propria(Box::new(ca));
        let der = fonte.der();
        assert_eq!(der, esperado);
        assert!(der.len() > 200, "DER de CA real, não stub: {}", der.len());
        assert_eq!(der[0], 0x30, "DER começa com a SEQUENCE do certificado");
    }

    #[test]
    fn xml_carrega_as_seis_portas_sorteadas() {
        let t = texto_openfire_xml(&[15401, 15402, 15403, 15404, 15405, 15406]);
        assert!(t.contains("<port>15401</port>"), "{t}");
        assert!(t.contains("<securePort>15402</securePort>"), "{t}");
        assert!(t.contains("<plain><port>15403</port></plain>"), "{t}");
        assert!(t.contains("<ssl><port>15404</port></ssl>"), "{t}");
        assert!(t.contains("<port>15405</port>"), "{t}");
        assert!(t.contains("<port>15406</port>"), "{t}");
        // Nenhuma porta padrão do pacote vaza pro texto:
        // a instância é a sorteada, não a de fábrica.
        assert!(!t.contains("5222"), "{t}");
        assert!(!t.contains("9090"), "{t}");
    }

    #[test]
    fn preparo_semeia_e_constroi_os_tres_depositos() {
        let t = texto_preparo(Path::new("/tmp/inst"), "alfa.test");
        assert!(t.contains("cp -a /etc/openfire/. \"$CONF\"/"), "{t}");
        assert!(t.contains("security/keystore"), "{t}");
        assert!(t.contains("security/truststore"), "{t}");
        assert!(t.contains("security/client.truststore"), "{t}");
        assert!(t.contains("-deststoretype JKS"), "{t}");
        assert!(t.contains("-storetype PKCS12"), "{t}");
        assert!(t.contains("-name \"alfa.test\""), "{t}");
        assert!(
            t.contains("/usr/lib/jvm/java-21-openjdk-amd64/bin/keytool"),
            "{t}"
        );
        // Os depósitos de fábrica saem antes dos novos:
        // certificado alheio na instância é fato errado.
        assert!(t.contains("rm -f \"$CONF/security/keystore\""), "{t}");
    }

    #[test]
    fn montagens_nunca_cobrem_os_plugins() {
        // A armadilha medida: montar sobre
        // /var/lib/openfire apaga o plugin admin. As
        // três montagens são subdiretórios nomeados.
        let m = montagens(Path::new("/tmp/inst"));
        assert_eq!(m.len(), 3);
        let destinos: Vec<String> = m.iter().map(|x| x.destino.display().to_string()).collect();
        assert_eq!(
            destinos,
            vec![
                "/etc/openfire",
                "/var/lib/openfire/embedded-db",
                "/var/log/openfire"
            ]
        );
        assert!(m.iter().all(|x| !x.somente_leitura));
        assert_eq!(m[0].origem, PathBuf::from("/tmp/inst/conf"));
        assert_eq!(m[1].origem, PathBuf::from("/tmp/inst/db"));
        assert_eq!(m[2].origem, PathBuf::from("/tmp/inst/varlog"));
    }

    #[test]
    fn ambiente_fixa_o_java_home_do_pacote() {
        let amb = ambiente();
        let mapa: std::collections::HashMap<_, _> =
            amb.iter().map(|(k, v)| (*k, v.clone())).collect();
        assert_eq!(
            mapa["JAVA_HOME"],
            PathBuf::from("/usr/lib/jvm/java-21-openjdk-amd64")
        );
        assert_eq!(mapa["OPENFIRE_HOME"], PathBuf::from("/usr/share/openfire"));
    }

    #[test]
    fn campo_tira_o_csrf_do_input_da_pagina() {
        let html = "<form><input type=\"hidden\" name=\"csrf\" value=\"token-123\"/>\
                    <input name=\"outro\" value=\"x\"/></form>";
        assert_eq!(campo(html, "csrf"), Some("token-123".to_string()));
        assert_eq!(campo(html, "ausente"), None);
        // Aspas simples também são HTML válido.
        let html = "<input name='csrf' value='t-9'>";
        assert_eq!(campo(html, "csrf"), Some("t-9".to_string()));
    }

    #[test]
    fn ocultos_so_os_hidden_com_valor() {
        let html = "<input type=\"hidden\" name=\"url\" value=\"%2F\"/>\
                    <input type=\"hidden\" name=\"login\" value=\"true\"/>\
                    <input type=\"text\" name=\"username\" value=\"\"/>\
                    <input type=\"hidden\" name=\"semvalor\"/>";
        let ocultos = campos_ocultos(html);
        assert_eq!(
            ocultos,
            vec![
                ("url".to_string(), "%2F".to_string()),
                ("login".to_string(), "true".to_string()),
            ]
        );
    }

    #[test]
    fn form_codifica_como_o_navegador() {
        assert_eq!(url_codificar("Create User"), "Create+User");
        assert_eq!(url_codificar("admin@alfa.test"), "admin%40alfa.test");
        assert_eq!(url_codificar("a&b=c"), "a%26b%3Dc");
        assert_eq!(
            codificar_form(&[
                ("csrf".to_string(), "t/1".to_string()),
                ("mode".to_string(), "embedded".to_string())
            ]),
            "csrf=t%2F1&mode=embedded"
        );
    }

    #[test]
    fn caminho_da_url_tira_esquema_e_host() {
        assert_eq!(
            caminho_da_url(
                "http://127.0.0.1:15401/user-properties.jsp?success=true",
                15401
            ),
            "/user-properties.jsp?success=true"
        );
        assert_eq!(caminho_da_url("/login.jsp", 15401), "/login.jsp");
        assert_eq!(
            caminho_da_url("setup-finished.jsp", 15401),
            "/setup-finished.jsp"
        );
    }

    #[test]
    fn deschuncar_junta_os_pedacos() {
        let bruto = b"5\r\nhello\r\n5\r\n worl\r\n1\r\nd\r\n0\r\n\r\n";
        assert_eq!(deschuncar(bruto), b"hello world".to_vec());
        // Pedaço truncado devolve o que deu pra ler, sem
        // inventar o resto.
        assert_eq!(deschuncar(b"a\r\ncurto"), Vec::<u8>::new());
    }

    #[test]
    fn url_codificar_espaco_vira_mais_e_resto_percentual() {
        // O braço do espaço é o que o formulário espera
        // (`+`, não `%20`): sem ele, a senha com espaço
        // chegaria diferente no console.
        assert_eq!(url_codificar("a b"), "a+b");
        assert_eq!(url_codificar("senha forte!"), "senha+forte%21");
        assert_eq!(url_codificar("ok-._~09azAZ"), "ok-._~09azAZ");
    }

    #[test]
    fn deschuncar_aceita_pedaco_que_fecha_exato_no_fim() {
        // O pedaço preenche o restante sem CRLF depois:
        // a fronteira é `<` — com `<=` ele seria
        // descartado como truncado.
        assert_eq!(deschuncar(b"3\r\nabc"), b"abc".to_vec());
        assert_eq!(deschuncar(b"3\r\nabc\r\n"), b"abc".to_vec());
    }

    #[test]
    fn achar_acha_no_inicio_no_meio_e_nao_acha() {
        assert_eq!(achar(b"hello", b"ll"), Some(2));
        assert_eq!(achar(b"abc", b"a"), Some(0));
        assert_eq!(achar(b"\r\n\r\n", b"\r\n\r\n"), Some(0));
        assert_eq!(achar(b"abc", b"z"), None);
    }

    #[test]
    fn campos_input_le_todas_as_tags_na_ordem() {
        let html = "<form>\
            <input type=\"hidden\" name=\"csrf\" value=\"tok123\">\
            <input name=\"usuario\">\
            <input type=\"submit\" value=\"Entrar\">\
            </form>";
        let campos = campos_input(html);
        assert_eq!(campos.len(), 2, "{campos:?}");
        assert_eq!(
            campos[0],
            (
                "csrf".to_string(),
                "hidden".to_string(),
                Some("tok123".to_string())
            )
        );
        assert_eq!(campos[1], ("usuario".to_string(), "text".to_string(), None));
    }

    #[test]
    fn resposta_bruta_separa_status_cabecalhos_e_corpo() {
        let bruta = RespostaBruta::de_bytes(
            b"HTTP/1.1 302 Found\r\nLocation: /setup/fim.jsp\r\nContent-Length: 5\r\n\r\nhello",
        )
        .expect("resposta válida");
        assert_eq!(bruta.status, 302);
        assert_eq!(
            bruta.cabecalho("location"),
            Some("/setup/fim.jsp".to_string())
        );
        assert_eq!(
            bruta.cabecalho("LOCATION"),
            Some("/setup/fim.jsp".to_string())
        );
        assert_eq!(bruta.cabecalho("x-ausente"), None);
        assert_eq!(bruta.corpo, "hello");
    }

    #[test]
    fn resposta_bruta_so_deschunca_quando_o_valor_diz_chunked() {
        // Transfer-Encoding presente mas sem "chunked":
        // o corpo é cru — a guarda é `&&`, não `||`.
        let bruta = RespostaBruta::de_bytes(
            b"HTTP/1.1 200 OK\r\nTransfer-Encoding: gzip\r\n\r\n5\r\nhello",
        )
        .expect("resposta válida");
        assert_eq!(bruta.corpo, "5\r\nhello");
        let bruta = RespostaBruta::de_bytes(
            b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n0\r\n\r\n",
        )
        .expect("resposta válida");
        assert_eq!(bruta.corpo, "hello");
        assert!(RespostaBruta::de_bytes(b"sem-cabecalho").is_err());
    }

    #[test]
    fn caminho_da_url_nos_quatro_formatos() {
        assert_eq!(
            caminho_da_url("http://127.0.0.1:9090/setup/index.jsp", 9090),
            "/setup/index.jsp"
        );
        assert_eq!(caminho_da_url("http://127.0.0.1:9090", 9090), "/");
        assert_eq!(caminho_da_url("/ja-e-caminho", 9090), "/ja-e-caminho");
        assert_eq!(caminho_da_url("relativo", 9090), "/relativo");
    }

    #[test]
    fn form_monta_os_pares_como_vieram() {
        assert_eq!(
            form(&[("a", "1"), ("b", "2")]),
            vec![
                ("a".to_string(), "1".to_string()),
                ("b".to_string(), "2".to_string())
            ]
        );
        assert!(form(&[]).is_empty());
    }

    #[test]
    fn pem_e_o_der_em_base64_com_quebra_de_64() {
        let curto = pem("CERTIFICATE", &[0x30, 0x03, 0x02, 0x01, 0x05]);
        assert_eq!(
            curto,
            "-----BEGIN CERTIFICATE-----\nMAMCAQU=\n-----END CERTIFICATE-----\n"
        );
        let longo = pem("CERTIFICATE", &[0xAB; 60]);
        assert_eq!(
            longo,
            "-----BEGIN CERTIFICATE-----\n\
             q6urq6urq6urq6urq6urq6urq6urq6urq6urq6urq6urq6urq6urq6urq6urq6ur\n\
             q6urq6urq6urq6ur\n\
             -----END CERTIFICATE-----\n"
        );
    }

    #[test]
    fn porta_livre_devolve_porta_ligavel_e_real() {
        let p = porta_livre().expect("sorteia");
        assert!(p > 1024, "porta real de uso, não sentinela: {p}");
        let l = std::net::TcpListener::bind(("127.0.0.1", p))
            .expect("a porta sorteada está livre de verdade");
        drop(l);
    }

    #[test]
    fn logs_do_arquivo_enumeram_de_um_e_o_rabo_inverte() {
        let dir = std::env::temp_dir().join(format!("e2e-openfire-testes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("cria dir");
        let p = dir.join("openfire.log");
        std::fs::write(&p, "l1\nl2\nl3\nl4\nl5\nl6\nl7").expect("escreve o log");
        let l = ler_logs_do_arquivo(&p);
        assert_eq!(l.len(), 7);
        assert_eq!((l[0].instante, l[0].texto.as_str()), (1, "l1"));
        assert_eq!((l[6].instante, l[6].texto.as_str()), (7, "l7"));
        assert_eq!(rabo_do_log(&p), "l7 | l6 | l5 | l4 | l3");
        assert!(ler_logs_do_arquivo(&dir.join("ausente.log")).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ambiente_refs_espelha_o_ambiente() {
        let amb = ambiente();
        let refs = ambiente_refs(&amb);
        assert_eq!(refs.len(), amb.len());
        for ((k, v), (rk, rv)) in amb.iter().zip(refs.iter()) {
            assert_eq!(k, rk);
            assert_eq!(v.as_path(), *rv);
        }
    }
}
