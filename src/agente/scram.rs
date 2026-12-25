//! Cliente SCRAM-SHA-256 (RFC 5802): client-first, prova e
//! verificação da assinatura do servidor. Cripto de
//! biblioteca (sha2/hmac/pbkdf2); o protocolo é nosso.

use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};

type HmacSha256 = Hmac<Sha256>;

pub struct ScramCliente {
    usuario: String,
    senha: String,
    nonce: String,
    client_first_bare: String,
    server_key: Vec<u8>,
    auth_message: String,
}

fn sha256(d: &[u8]) -> Vec<u8> {
    let mut h = Sha256::new();
    h.update(d);
    h.finalize().to_vec()
}

fn hmac(key: &[u8], msg: &[u8]) -> Vec<u8> {
    let mut m = <HmacSha256 as Mac>::new_from_slice(key).expect("hmac");
    m.update(msg);
    m.finalize().into_bytes().to_vec()
}

fn nonce_novo() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{:x}{:x}", nanos, std::process::id())
}

impl ScramCliente {
    pub fn new(usuario: &str, senha: &str) -> Self {
        ScramCliente {
            usuario: usuario.to_string(),
            senha: senha.to_string(),
            nonce: nonce_novo(),
            client_first_bare: String::new(),
            server_key: Vec::new(),
            auth_message: String::new(),
        }
    }

    /// O conteúdo do `<auth>` inicial, em base64.
    pub fn primeiro(&mut self) -> String {
        self.client_first_bare = format!("n={},r={}", self.usuario, self.nonce);
        B64.encode(format!("n,,{}", self.client_first_bare))
    }

    /// Recebe o `<challenge>` (base64) e devolve o conteúdo do
    /// `<response>` (base64). Guarda o que a verificação do
    /// `<success>` precisa.
    pub fn responder(&mut self, challenge_b64: &str) -> Result<String, String> {
        let bruto = B64
            .decode(challenge_b64.trim())
            .map_err(|e| format!("challenge não é base64: {e}"))?;
        let server_first = String::from_utf8_lossy(&bruto).to_string();
        let mut nonce_srv = None;
        let mut salt = None;
        let mut iter = None;
        for parte in server_first.split(',') {
            if let Some(v) = parte.strip_prefix("r=") {
                nonce_srv = Some(v.to_string());
            } else if let Some(v) = parte.strip_prefix("s=") {
                salt = Some(B64.decode(v).map_err(|e| format!("salt inválido: {e}"))?);
            } else if let Some(v) = parte.strip_prefix("i=") {
                iter = Some(v.parse::<u32>().map_err(|_| "i= inválido")?);
            }
        }
        let nonce_srv = nonce_srv.ok_or("server-first sem r=")?;
        if !nonce_srv.starts_with(&self.nonce) {
            return Err("nonce do servidor não estende o do cliente".to_string());
        }
        let salt = salt.ok_or("server-first sem s=")?;
        let iter = iter.ok_or("server-first sem i=")?;

        let mut salted = vec![0u8; 32];
        pbkdf2::pbkdf2::<HmacSha256>(self.senha.as_bytes(), &salt, iter, &mut salted)
            .map_err(|_| "pbkdf2 falhou")?;
        let client_key = hmac(&salted, b"Client Key");
        let stored_key = sha256(&client_key);
        self.server_key = hmac(&salted, b"Server Key");
        let sem_prova = format!("c=biws,r={nonce_srv}");
        self.auth_message = format!("{},{server_first},{sem_prova}", self.client_first_bare);
        let assinatura = hmac(&stored_key, self.auth_message.as_bytes());
        let prova: Vec<u8> = client_key
            .iter()
            .zip(assinatura.iter())
            .map(|(a, b)| a ^ b)
            .collect();
        Ok(B64.encode(format!("{sem_prova},p={}", B64.encode(prova))))
    }

    /// Confere o `v=` do `<success>` contra a assinatura
    /// esperada do servidor.
    pub fn conferir_sucesso(&self, success_b64: &str) -> Result<(), String> {
        let bruto = B64
            .decode(success_b64.trim())
            .map_err(|e| format!("success não é base64: {e}"))?;
        let texto = String::from_utf8_lossy(&bruto).to_string();
        let v = texto
            .split(',')
            .find_map(|p| p.strip_prefix("v="))
            .ok_or("success sem v=")?;
        let recebida = B64.decode(v).map_err(|e| format!("v= inválido: {e}"))?;
        let esperada = hmac(&self.server_key, self.auth_message.as_bytes());
        if recebida == esperada {
            Ok(())
        } else {
            Err("assinatura do servidor não confere".to_string())
        }
    }
}
