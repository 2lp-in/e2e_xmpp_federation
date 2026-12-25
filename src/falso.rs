//! O driver falso: implementação de referência do contrato,
//! em memória, sem servidor nenhum. É a régua mecânica dos
//! drivers reais — a mesma suíte de contrato que roda contra
//! ele roda contra cada driver de verdade.

use std::collections::BTreeSet;

use crate::driver::{
    AnuncioDisco, Capacidades, CenarioCertificado, Driver, Enderecos, ErroDriver, LinhaLog, Pedido,
    ProvaDesmontagem,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Estado {
    NaoProvisionada,
    Provisionada,
    Desmontada,
}

pub struct DriverFalso {
    estado: Estado,
    pedido: Option<Pedido>,
    capacidades: Capacidades,
    contas: BTreeSet<String>,
    logs: Vec<LinhaLog>,
    instante: u64,
}

impl Default for DriverFalso {
    fn default() -> Self {
        Self::new()
    }
}

impl DriverFalso {
    pub fn new() -> Self {
        DriverFalso {
            estado: Estado::NaoProvisionada,
            pedido: None,
            capacidades: Capacidades::default(),
            contas: BTreeSet::new(),
            logs: Vec::new(),
            instante: 0,
        }
    }

    /// O cenário de certificado da instância, se provisionada.
    pub fn cenario(&self) -> Option<CenarioCertificado> {
        self.pedido.as_ref().map(|p| p.cenario)
    }

    fn registrar(&mut self, texto: impl Into<String>) {
        self.instante += 1;
        self.logs.push(LinhaLog {
            instante: self.instante,
            texto: texto.into(),
        });
    }

    fn dominio(&self) -> Result<&str, ErroDriver> {
        self.pedido
            .as_ref()
            .map(|p| p.dominio.as_str())
            .ok_or_else(|| ErroDriver::Provisionamento("instância não provisionada".to_string()))
    }
}

impl Driver for DriverFalso {
    fn provisionar(&mut self, pedido: &Pedido) -> Result<(), ErroDriver> {
        if self.estado != Estado::NaoProvisionada {
            return Err(ErroDriver::Provisionamento(format!(
                "instância já provisionada ou desmontada (domínio {})",
                pedido.dominio
            )));
        }
        if !pedido.dominio.ends_with(".test") {
            return Err(ErroDriver::Provisionamento(format!(
                "domínio fora da bancada (esperado sob .test): {}",
                pedido.dominio
            )));
        }
        self.capacidades = pedido.capacidades.clone();
        self.pedido = Some(pedido.clone());
        self.estado = Estado::Provisionada;
        self.registrar(format!(
            "provisionada {} cenario={:?}",
            pedido.dominio, pedido.cenario
        ));
        Ok(())
    }

    fn criar_conta(&mut self, usuario: &str, _senha: &str) -> Result<(), ErroDriver> {
        match self.estado {
            Estado::NaoProvisionada => Err(ErroDriver::Provisionamento(
                "criar_conta antes de provisionar".to_string(),
            )),
            Estado::Desmontada => Err(ErroDriver::Conta(format!(
                "instância desmontada; conta {usuario} recusada"
            ))),
            Estado::Provisionada => {
                if !self.contas.insert(usuario.to_string()) {
                    return Err(ErroDriver::Conta(format!(
                        "conta duplicada: {usuario}"
                    )));
                }
                self.registrar(format!("conta criada {usuario}"));
                Ok(())
            }
        }
    }

    fn enderecos(&self) -> Result<Enderecos, ErroDriver> {
        if self.estado != Estado::Provisionada {
            return Err(ErroDriver::Endereco(format!(
                "endereços pedidos fora do estado provisionada: {:?}",
                self.estado
            )));
        }
        let direct = if self.capacidades.direct_tls {
            Some(5223)
        } else {
            None
        };
        Ok(Enderecos {
            host: "127.0.0.1".to_string(),
            c2s_starttls: Some(5222),
            c2s_direct_tls: direct,
            s2s_starttls: Some(5269),
            s2s_direct_tls: if self.capacidades.direct_tls {
                Some(5270)
            } else {
                None
            },
        })
    }

    fn ler_disco(&mut self) -> Result<AnuncioDisco, ErroDriver> {
        if self.estado != Estado::Provisionada {
            return Err(ErroDriver::Disco(format!(
                "disco pedido fora do estado provisionada: {:?}",
                self.estado
            )));
        }
        let dominio = self.dominio()?.to_string();
        let mut features = vec![
            "http://jabber.org/protocol/disco#info".to_string(),
            "http://jabber.org/protocol/disco#items".to_string(),
        ];
        if self.capacidades.mam {
            features.push("urn:xmpp:mam:2".to_string());
        }
        if self.capacidades.carbons {
            features.push("urn:xmpp:carbons:2".to_string());
        }
        if self.capacidades.stream_management {
            features.push("urn:xmpp:sm:3".to_string());
        }
        if self.capacidades.dialback {
            features.push("urn:xmpp:features:dialback".to_string());
        }
        let vars: String = features
            .iter()
            .map(|v| format!("<feature var='{v}'/>"))
            .collect();
        let info = format!(
            "<query xmlns='http://jabber.org/protocol/disco#info'>\
             <identity category='server' type='im' name='{dominio}'/>{vars}</query>"
        );
        let items = format!(
            "<query xmlns='http://jabber.org/protocol/disco#items'>\
             <item jid='conference.{dominio}'/></query>"
        );
        self.registrar("disco lido");
        Ok(AnuncioDisco { info, items })
    }

    fn coletar_logs(&self) -> Result<Vec<LinhaLog>, ErroDriver> {
        if self.estado == Estado::NaoProvisionada {
            return Err(ErroDriver::LogIndisponivel(
                "nenhum log antes de provisionar".to_string(),
            ));
        }
        Ok(self.logs.clone())
    }

    fn desmontar(&mut self) -> Result<ProvaDesmontagem, ErroDriver> {
        if self.estado != Estado::Provisionada {
            return Err(ErroDriver::Desmontagem(format!(
                "desmontar fora do estado provisionada: {:?}",
                self.estado
            )));
        }
        self.estado = Estado::Desmontada;
        self.registrar("desmontada");
        Ok(ProvaDesmontagem {
            processo_ausente: true,
            portas_livres: true,
            diretorio_removido: true,
        })
    }

    fn capacidades(&self) -> &Capacidades {
        &self.capacidades
    }
}
