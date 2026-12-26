//! Certificados do peer s2s: a CA da bancada (que mora na
//! `Rede`, compartilhada pelos peers do cenário), as
//! variantes de folha por cenário e o verificador de
//! certificado de cliente que aceita EKU serverAuth — o
//! ponto do burburinho#50.

use std::sync::{Arc, Mutex};

use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, UnixTime};
use rustls::server::danger::{ClientCertVerified, ClientCertVerifier};
use rustls::{DistinguishedName, Error as ErroTls, SignatureScheme};

/// A CA da bancada s2s. Uma por `Rede`: os peers do
/// cenário confiam nela e recebem folhas dela.
pub struct CaBancada {
    cert: rcgen::Certificate,
    key: rcgen::KeyPair,
    pub der: Vec<u8>,
}

/// A janela de validade dos certificados da bancada.
/// O padrão do rcgen (1975–4096) é medido como defeito
/// contra um SUT real: o `pkix` do ejabberd 23.10
/// agenda o aviso de expiração com um timer do Erlang
/// proporcional ao prazo que falta, e o prazo de
/// ~2070 anos estoura o `start_timer` (badarg) — o
/// processo do pkix morre e NENHUM certificado carrega
/// (todo listener TLS vira `no_certfile`), achado do
/// ticket #7. A janela abaixo é folgada pra bancada
/// (2020–2035) e curta o bastante pro timer caber:
/// medido com folha de 9 anos, o pkix sobe limpo.
fn janela(params: &mut rcgen::CertificateParams) {
    params.not_before = rcgen::date_time_ymd(2020, 1, 1);
    params.not_after = rcgen::date_time_ymd(2035, 1, 1);
}

impl CaBancada {
    pub fn nova() -> CaBancada {
        let mut params = rcgen::CertificateParams::new(vec!["ca.bancada.test".to_string()])
            .expect("params da CA");
        janela(&mut params);
        // DN próprio e distinto do das folhas: com o DN
        // padrão do rcgen ("rcgen self signed cert") em
        // todos os certificados, o OpenSSL trata a folha
        // como autoassinada (emissor == assunto) e a cadeia
        // não monta — achado do ticket #6 contra o Prosody
        // real; o webpki nem ligava.
        params
            .distinguished_name
            .push(rcgen::DnType::CommonName, "ca.bancada.test");
        params.is_ca = rcgen::IsCa::Ca(rcgen::BasicConstraints::Unconstrained);
        params.key_usages = vec![
            rcgen::KeyUsagePurpose::KeyCertSign,
            rcgen::KeyUsagePurpose::CrlSign,
        ];
        let key = rcgen::KeyPair::generate().expect("chave da CA");
        let cert = params.self_signed(&key).expect("CA autoassinada");
        let der = cert.der().to_vec();
        CaBancada { cert, key, der }
    }

    /// Emite a folha de um domínio com os EKUs pedidos.
    pub fn folha(
        &self,
        dominio: &str,
        ekus: &[rcgen::ExtendedKeyUsagePurpose],
    ) -> (Vec<CertificateDer<'static>>, PrivateKeyDer<'static>) {
        let mut params =
            rcgen::CertificateParams::new(vec![dominio.to_string()]).expect("params folha");
        janela(&mut params);
        params
            .distinguished_name
            .push(rcgen::DnType::CommonName, dominio);
        params.extended_key_usages = ekus.to_vec();
        let key = rcgen::KeyPair::generate().expect("chave folha");
        let cert = params
            .signed_by(&key, &self.cert, &self.key)
            .expect("folha assinada");
        (
            vec![
                CertificateDer::from(cert.der().to_vec()),
                CertificateDer::from(self.der.clone()),
            ],
            PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der())),
        )
    }
}

/// Folha autoassinada fora de qualquer CA: o cenário de
/// recusa.
pub fn folha_autoassinada(dominio: &str) -> (Vec<CertificateDer<'static>>, PrivateKeyDer<'static>) {
    let mut params = rcgen::CertificateParams::new(vec![dominio.to_string()]).expect("params auto");
    janela(&mut params);
    params
        .distinguished_name
        .push(rcgen::DnType::CommonName, dominio);
    params.extended_key_usages = vec![
        rcgen::ExtendedKeyUsagePurpose::ServerAuth,
        rcgen::ExtendedKeyUsagePurpose::ClientAuth,
    ];
    let key = rcgen::KeyPair::generate().expect("chave auto");
    let cert = params.self_signed(&key).expect("autoassinada");
    (
        vec![CertificateDer::from(cert.der().to_vec())],
        PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der())),
    )
}

/// O que o verificador registrou do certificado de cliente
/// apresentado: a folha em DER, pra camada XMPP conferir o
/// nome contra o domínio declarado no stream.
#[derive(Clone, Default, Debug)]
pub struct RegistroCert {
    pub folha: Arc<Mutex<Option<Vec<u8>>>>,
}

/// Verificador de certificado de cliente da bancada.
///
/// A cadeia tem que fechar na CA da bancada com uso
/// **serverAuth** — Completo e EstiloLetsEncrypt passam; o
/// clientAuth NÃO é exigido (exigir era o defeito do
/// burburinho#50). A conferência de nome (certificado é do
/// domínio declarado?) é da camada XMPP, com a folha que
/// fica registrada aqui.
#[derive(Debug)]
pub struct VerificadorBancada {
    ca_der: Vec<u8>,
    registro: RegistroCert,
    assuntos: Vec<DistinguishedName>,
}

impl VerificadorBancada {
    pub fn novo(ca_der: Vec<u8>, registro: RegistroCert) -> VerificadorBancada {
        let mut store = rustls::RootCertStore::empty();
        store
            .add(CertificateDer::from(ca_der.clone()))
            .expect("CA da bancada");
        let assuntos = store.subjects();
        VerificadorBancada {
            ca_der,
            registro,
            assuntos,
        }
    }
}

fn provedor() -> rustls::crypto::CryptoProvider {
    rustls::crypto::aws_lc_rs::default_provider()
}

impl ClientCertVerifier for VerificadorBancada {
    fn verify_client_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        now: UnixTime,
    ) -> Result<ClientCertVerified, ErroTls> {
        let cert = webpki::EndEntityCert::try_from(end_entity)
            .map_err(|_| ErroTls::InvalidCertificate(rustls::CertificateError::BadEncoding))?;
        let ca = CertificateDer::from(self.ca_der.clone());
        let ancora = webpki::anchor_from_trusted_cert(&ca)
            .map_err(|_| ErroTls::InvalidCertificate(rustls::CertificateError::BadEncoding))?;
        cert.verify_for_usage(
            provedor().signature_verification_algorithms.all,
            &[ancora],
            intermediates,
            now,
            webpki::KeyUsage::server_auth(),
            None,
            None,
        )
        .map_err(|_| ErroTls::InvalidCertificate(rustls::CertificateError::BadEncoding))?;
        *self.registro.folha.lock().unwrap() = Some(end_entity.as_ref().to_vec());
        Ok(ClientCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, ErroTls> {
        let algs = provedor().signature_verification_algorithms;
        let candidatos = algs
            .mapping
            .iter()
            .find(|(scheme, _)| *scheme == dss.scheme)
            .map(|(_, lista)| *lista)
            .ok_or(ErroTls::PeerMisbehaved(
                rustls::PeerMisbehaved::SignedHandshakeWithUnadvertisedSigScheme,
            ))?;
        let ee = webpki::EndEntityCert::try_from(cert)
            .map_err(|_| ErroTls::InvalidCertificate(rustls::CertificateError::BadEncoding))?;
        for alg in candidatos {
            if ee.verify_signature(*alg, message, dss.signature()).is_ok() {
                return Ok(rustls::client::danger::HandshakeSignatureValid::assertion());
            }
        }
        Err(ErroTls::InvalidCertificate(
            rustls::CertificateError::BadEncoding,
        ))
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, ErroTls> {
        let algs = provedor().signature_verification_algorithms;
        let candidatos = algs
            .mapping
            .iter()
            .find(|(scheme, _)| *scheme == dss.scheme)
            .map(|(_, lista)| *lista)
            .ok_or(ErroTls::PeerMisbehaved(
                rustls::PeerMisbehaved::SignedHandshakeWithUnadvertisedSigScheme,
            ))?;
        let ee = webpki::EndEntityCert::try_from(cert)
            .map_err(|_| ErroTls::InvalidCertificate(rustls::CertificateError::BadEncoding))?;
        ee.verify_signature(candidatos[0], message, dss.signature())
            .map_err(|_| ErroTls::InvalidCertificate(rustls::CertificateError::BadEncoding))?;
        Ok(rustls::client::danger::HandshakeSignatureValid::assertion())
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        provedor()
            .signature_verification_algorithms
            .supported_schemes()
    }

    fn root_hint_subjects(&self) -> &[DistinguishedName] {
        &self.assuntos
    }

    fn client_auth_mandatory(&self) -> bool {
        // Opcional na camada TLS: quem não tem certificado
        // pode seguir pro dialback; a decisão de aceitar é
        // da negociação XMPP (e da política `segura`).
        false
    }
}

/// A folha registrada é válida pro domínio? (Nome do
/// certificado = domínio declarado no stream.)
pub fn folha_e_do_dominio(folha_der: &[u8], dominio: &str) -> bool {
    let der = CertificateDer::from(folha_der.to_vec());
    let cert = match webpki::EndEntityCert::try_from(&der) {
        Ok(c) => c,
        Err(_) => return false,
    };
    let nome = match rustls::pki_types::ServerName::try_from(dominio.to_string()) {
        Ok(n) => n,
        Err(_) => return false,
    };
    cert.verify_is_valid_for_subject_name(&nome).is_ok()
}

#[cfg(test)]
mod testes {
    use super::janela;

    #[test]
    fn janela_e_a_registrada_2020_2035() {
        // A janela é um fato medido contra o ejabberd
        // (o pkix morre com o padrão 1975–4096 do rcgen):
        // esvaziar esta função devolve o padrão e o
        // defeito volta — este teste é quem cobra.
        let mut params = rcgen::CertificateParams::new(vec!["x.test".to_string()])
            .expect("params de teste");
        janela(&mut params);
        assert_eq!(params.not_before, rcgen::date_time_ymd(2020, 1, 1));
        assert_eq!(params.not_after, rcgen::date_time_ymd(2035, 1, 1));
    }
}
