//! O comando único do instrumento (ticket #10):
//! seleciona as trilhas, roda a rodada, desmonta tudo
//! e deixa o pacote de auditoria em matriz em
//! `docs/sessions/<data>-<id>/`. O desenho mora em
//! `docs/runner.md`.
//!
//! Uso:
//!   runner [--trilha <trilha>]... [--saida <dir>]
//!          [--data <AAAA-MM-DD>] [--id <id>]
//!
//! Trilhas: contrato:falso, c2s:prosody, s2s:federacao, s2s:federacao-le,
//! c2s:burburinho, c2s:ejabberd, c2s:openfire, s2s:openfire,
//! s2s:prosody, s2s:burburinho, s2s:ejabberd,
//! c2s:burburinho-protoxeps, c2s:cochicho-protoxeps,
//! c2s:burburinho-muc, c2s:cochicho×prosody,
//! c2s:cochicho×burburinho, c2s:cochicho-via-sereno.
//! Sem --trilha: contrato:falso (demonstração sem
//! servidor). Código de saída: 0 sem falha, 1 com
//! falha (a rodada para nela), 2 erro de uso.

use e2e_xmpp_federation::rodada::{Trilha, escrever_pacote, executar_rodada, placar_matriz};
use std::path::PathBuf;
use std::process::ExitCode;

fn uso() -> ExitCode {
    eprintln!(
        "uso: runner [--trilha <contrato:falso|c2s:prosody|c2s:burburinho|c2s:ejabberd|c2s:openfire|s2s:prosody|s2s:burburinho|s2s:ejabberd|s2s:openfire|s2s:federacao|s2s:federacao-le|c2s:burburinho-protoxeps|c2s:cochicho-protoxeps|c2s:burburinho-muc|c2s:cochicho×prosody|c2s:cochicho×burburinho|c2s:cochicho-via-sereno>]... [--saida <dir>] [--data <AAAA-MM-DD>] [--id <id>]"
    );
    ExitCode::from(2)
}

/// A data de hoje em UTC, sem dependência de relógio
/// de parede formatado: dias desde a epoch → data
/// civil (algoritmo de Howard Hinnant).
fn hoje_e_id() -> (String, String) {
    let agora = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    de_epoch(agora.as_secs())
}

/// Segundos desde a época Unix → (data, id) em UTC.
/// Pura: é a metade testável de `hoje_e_id`.
fn de_epoch(total_segundos: u64) -> (String, String) {
    let dias = (total_segundos / 86_400) as i64;
    let segundos = total_segundos % 86_400;
    let z = dias + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let ano = if m <= 2 { y + 1 } else { y };
    (
        format!("{ano:04}-{m:02}-{d:02}"),
        format!(
            "{:02}{:02}{:02}",
            segundos / 3600,
            (segundos % 3600) / 60,
            segundos % 60
        ),
    )
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut trilhas: Vec<Trilha> = Vec::new();
    let mut saida = PathBuf::from("docs/sessions");
    let (hoje, id_auto) = hoje_e_id();
    let mut data = hoje;
    let mut id = id_auto;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--trilha" => {
                i += 1;
                let Some(valor) = args.get(i) else {
                    return uso();
                };
                let trilha = match valor.as_str() {
                    "contrato:falso" => Trilha::ContratoFalso,
                    "c2s:prosody" => Trilha::C2sProsody,
                    "c2s:ejabberd" => Trilha::C2sEjabberd,
                    "s2s:ejabberd" => Trilha::S2sEjabberd,
                    "c2s:openfire" => Trilha::C2sOpenfire,
                    "s2s:openfire" => Trilha::S2sOpenfire,
                    "c2s:burburinho" => Trilha::C2sBurburinho,
                    "s2s:prosody" => Trilha::S2sProsody,
                    "s2s:burburinho" => Trilha::S2sBurburinho,
                    "s2s:federacao" => Trilha::Federacao,
                    "s2s:federacao-le" => Trilha::FederacaoLe,
                    "c2s:burburinho-protoxeps" => Trilha::CensoBurburinho,
                    "c2s:cochicho-protoxeps" => Trilha::CensoCochicho,
                    "c2s:burburinho-muc" => Trilha::MucBurburinho,
                    "c2s:cochicho×prosody" => Trilha::CochichoProsody,
                    "c2s:cochicho×burburinho" => Trilha::CochichoBurburinho,
                    "c2s:cochicho-via-sereno" => Trilha::CochichoViaSereno,
                    outro => {
                        eprintln!("trilha desconhecida: {outro}");
                        return uso();
                    }
                };
                trilhas.push(trilha);
            }
            "--saida" => {
                i += 1;
                let Some(valor) = args.get(i) else {
                    return uso();
                };
                saida = PathBuf::from(valor);
            }
            "--data" => {
                i += 1;
                let Some(valor) = args.get(i) else {
                    return uso();
                };
                data = valor.clone();
            }
            "--id" => {
                i += 1;
                let Some(valor) = args.get(i) else {
                    return uso();
                };
                id = valor.clone();
            }
            "--help" | "-h" => {
                return uso();
            }
            outro => {
                eprintln!("argumento desconhecido: {outro}");
                return uso();
            }
        }
        i += 1;
    }
    if trilhas.is_empty() {
        trilhas.push(Trilha::ContratoFalso);
    }
    let comando = format!(
        "runner {}",
        trilhas
            .iter()
            .map(|t| format!("--trilha {}", t.nome()))
            .collect::<Vec<_>>()
            .join(" ")
    );
    let rodada = executar_rodada(trilhas);
    match escrever_pacote(&rodada, &saida, &data, &id, &comando) {
        Ok(pacote) => {
            println!("pacote: {}", pacote.display());
            println!("{}", placar_matriz(&rodada));
            if let Some((trilha, funcao)) = &rodada.parada {
                println!("rodada parada na trilha {trilha}, função {funcao}");
            }
            ExitCode::from(rodada.codigo_saida() as u8)
        }
        Err(e) => {
            eprintln!("escrever o pacote falhou: {e}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn par(segundos: u64) -> (String, String) {
        de_epoch(segundos)
    }

    #[test]
    fn epoch_zero_e_a_origem() {
        assert_eq!(par(0), ("1970-01-01".to_string(), "000000".to_string()));
    }

    #[test]
    fn fim_do_dia_nao_vira_a_data() {
        assert_eq!(
            par(86_399),
            ("1970-01-01".to_string(), "235959".to_string())
        );
    }

    #[test]
    fn marco_de_1970_discrimina_os_termos_de_yoe() {
        // Encontrado por varredura: nesta data os
        // termos doe/36_524 trocam o ano se o `+` virar
        // `-` ou `*` na expressão de yoe.
        assert_eq!(
            par(5_097_600),
            ("1970-03-01".to_string(), "000000".to_string())
        );
    }

    #[test]
    fn inicio_de_era_tem_doe_zero() {
        // 2000-03-01 abre uma era de 400 anos (doe=0):
        // o termo final de yoe é 0/146_096 aqui, e a
        // troca do `-` por `/` dividiria por zero.
        assert_eq!(
            par(951_868_800),
            ("2000-03-01".to_string(), "000000".to_string())
        );
    }

    #[test]
    fn ano_2000_tem_29_de_fevereiro() {
        assert_eq!(
            par(951_782_400),
            ("2000-02-29".to_string(), "000000".to_string())
        );
    }

    #[test]
    fn virada_de_ano_e_de_segundos() {
        assert_eq!(
            par(1_767_225_600),
            ("2026-01-01".to_string(), "000000".to_string())
        );
        assert_eq!(
            par(1_767_225_661),
            ("2026-01-01".to_string(), "000101".to_string())
        );
    }

    #[test]
    fn data_conhecida_desta_bancada() {
        assert_eq!(
            par(1_798_329_600),
            ("2026-12-27".to_string(), "000000".to_string())
        );
    }

    #[test]
    fn ano_2100_nao_e_bissexto() {
        assert_eq!(
            par(4_102_444_799),
            ("2099-12-31".to_string(), "235959".to_string())
        );
        assert_eq!(
            par(4_102_444_800),
            ("2100-01-01".to_string(), "000000".to_string())
        );
    }
}
