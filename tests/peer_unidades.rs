//! Unidades do certificado do peer: a conferência de nome
//! que separa o EXTERNAL legítimo do certificado de outro
//! domínio.

use e2e_xmpp_federation::peer::cert::{CaBancada, folha_e_do_dominio};

#[test]
fn folha_so_e_do_dominio_dela() {
    let ca = CaBancada::nova();
    let (cadeia, _chave) = ca.folha(
        "alfa.test",
        &[
            rcgen::ExtendedKeyUsagePurpose::ServerAuth,
            rcgen::ExtendedKeyUsagePurpose::ClientAuth,
        ],
    );
    let folha = cadeia[0].as_ref();
    assert!(folha_e_do_dominio(folha, "alfa.test"));
    assert!(!folha_e_do_dominio(folha, "beta.test"));
    assert!(!folha_e_do_dominio(folha, "alfa.test.evil.test"));
    assert!(!folha_e_do_dominio(b"nao-e-der", "alfa.test"));
    assert!(!folha_e_do_dominio(&[], "alfa.test"));
}
