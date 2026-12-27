//! e2e_xmpp_federation
//!
//! Instrumento E2E de XMPP: bancada descartável e
//! multi-servidor pra provar c2s e s2s de ponta a ponta.
//! A especificação vigente é a SPEC-001
//! (`docs/spec/SPEC-001-protocolo-e2e-xmpp.md`).

pub mod agente;
pub mod burburinho;
pub mod cochicho;
pub mod conteiner;
pub mod contrato;
pub mod dns;
pub mod driver;
pub mod ejabberd;
pub mod falso;
pub mod openfire;
pub mod peer;
pub mod prosody;
pub mod rodada;
pub mod sereno;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn hello() -> &'static str {
    "Hello, Gosplan!"
}
