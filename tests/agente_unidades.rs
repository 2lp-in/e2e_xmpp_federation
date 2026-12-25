//! Unidades do agente: o leitor de XML byte a byte e o
//! cliente SCRAM, exercitados direto, sem rede — os cantos
//! que a coreografia ponta a ponta não distingue (aspas com
//! `>` dentro, declaração XML, ruído fora de elemento,
//! classes de erro de leitura, nonce do SCRAM).

use std::io::{Cursor, Error, ErrorKind, Read};

use e2e_xmpp_federation::agente::scram::ScramCliente;
use e2e_xmpp_federation::agente::stanza::{ErroLeitura, EventoXml, LeitorXml};

fn leitor(s: &str) -> LeitorXml<Cursor<Vec<u8>>> {
    LeitorXml::new(Cursor::new(s.as_bytes().to_vec()))
}

#[test]
fn declaracao_xml_nao_vira_elemento() {
    let mut l = leitor("<?xml version='1.0' encoding='UTF-8'?><stream:stream from='alfa.test'>");
    match l.proximo() {
        Ok(Some(EventoXml::Abertura(a))) => assert!(a.contains("stream:stream"), "{a}"),
        outro => panic!("esperava Abertura, veio {outro:?}"),
    }
}

#[test]
fn texto_fora_de_elemento_e_ruido() {
    let mut l = leitor("  lixo \n<presence/>");
    match l.proximo() {
        Ok(Some(EventoXml::Elemento(e))) => assert_eq!(e, "<presence/>"),
        outro => panic!("esperava o elemento limpo, veio {outro:?}"),
    }
}

#[test]
fn abertura_e_fecho_de_stream_tem_eventos_proprios() {
    let mut l = leitor("<stream:stream from='alfa.test'>");
    assert!(matches!(l.proximo(), Ok(Some(EventoXml::Abertura(_)))));
    let mut l = leitor("</stream:stream>");
    assert!(matches!(l.proximo(), Ok(Some(EventoXml::FechoStream))));
}

#[test]
fn maior_dentro_de_aspas_nao_fecha_a_tag() {
    let entrada = "<message data='a>b'><body>oi</body></message>";
    let mut l = leitor(entrada);
    match l.proximo() {
        Ok(Some(EventoXml::Elemento(e))) => assert_eq!(e, entrada),
        outro => panic!("esperava o elemento inteiro, veio {outro:?}"),
    }
}

#[test]
fn comentario_dentro_do_elemento_nao_apaga_o_comeco() {
    let entrada = "<message><body>a</body><!-- nota --></message>";
    let mut l = leitor(entrada);
    match l.proximo() {
        Ok(Some(EventoXml::Elemento(e))) => assert_eq!(e, entrada),
        outro => panic!("esperava o elemento inteiro, veio {outro:?}"),
    }
}

#[test]
fn stream_autofechado_e_elemento_nao_abertura() {
    // `<stream:stream/>` é um elemento comum, não a abertura
    // de um stream: a abertura exige a tag não-autofechada.
    let mut l = leitor("<stream:stream/>");
    match l.proximo() {
        Ok(Some(EventoXml::Elemento(e))) => assert_eq!(e, "<stream:stream/>"),
        outro => panic!("esperava Elemento, veio {outro:?}"),
    }
}

#[test]
fn maior_dentro_de_aspas_em_tag_autofechada() {
    // Sem o rastreio de aspas, o '>' dentro do atributo
    // fecharia a tag no meio e o elemento nunca se formaria.
    let entrada = "<presence data='a>b'/>";
    let mut l = leitor(entrada);
    match l.proximo() {
        Ok(Some(EventoXml::Elemento(e))) => assert_eq!(e, entrada),
        outro => panic!("esperava o elemento inteiro, veio {outro:?}"),
    }
}

#[test]
fn aninhamento_e_autofecho_contam_direito() {
    let entrada = "<iq type='result'><query><item jid='a@b'/></query></iq>";
    let mut l = leitor(entrada);
    match l.proximo() {
        Ok(Some(EventoXml::Elemento(e))) => assert_eq!(e, entrada),
        outro => panic!("esperava o elemento inteiro, veio {outro:?}"),
    }
}

struct SempreFalha(ErrorKind);

impl Read for SempreFalha {
    fn read(&mut self, _buf: &mut [u8]) -> std::io::Result<usize> {
        Err(Error::from(self.0))
    }
}

#[test]
fn wouldblock_e_timeout_sao_timeout_de_leitura() {
    for kind in [ErrorKind::WouldBlock, ErrorKind::TimedOut] {
        let mut l = LeitorXml::new(SempreFalha(kind));
        assert!(
            matches!(l.proximo(), Err(ErroLeitura::Timeout)),
            "{kind:?} devia ser Timeout"
        );
    }
}

#[test]
fn erro_de_io_nao_vira_timeout() {
    let mut l = LeitorXml::new(SempreFalha(ErrorKind::BrokenPipe));
    assert!(matches!(l.proximo(), Err(ErroLeitura::Io(_))));
}

#[test]
fn fim_do_fluxo_e_fim() {
    let mut l = leitor("");
    assert!(matches!(l.proximo(), Err(ErroLeitura::Fim)));
}

#[test]
fn scram_de_clientes_distintos_tem_nonces_distintos() {
    use base64::Engine;
    let dec = |s: &str| {
        String::from_utf8(
            base64::engine::general_purpose::STANDARD
                .decode(s)
                .expect("base64"),
        )
        .expect("utf8")
    };
    let mut a = ScramCliente::new("alice", "senha");
    let mut b = ScramCliente::new("alice", "senha");
    let pa = dec(&a.primeiro());
    let pb = dec(&b.primeiro());
    assert!(pa.starts_with("n,,n=alice,r="), "{pa}");
    let nonce_a = pa.rsplit("r=").next().unwrap_or("");
    let nonce_b = pb.rsplit("r=").next().unwrap_or("");
    assert!(!nonce_a.is_empty(), "nonce vazio em {pa}");
    assert_ne!(nonce_a, nonce_b, "nonces deviam diferir");
}
