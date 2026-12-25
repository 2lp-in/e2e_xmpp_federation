# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- Harness descartável do Burburinho (ticket #9): o primeiro
  sistema sob teste da casa em `src/burburinho.rs` — binário
  construído do commit pinado no driver e registrado na
  rodada, confiança na CA da bancada por `SSL_CERT_FILE`,
  DNS de bancada em namespace de montagem; suíte de
  contrato, rodada c2s (C1–C8) e rodada s2s (EXTERNAL,
  certificado estilo Let's Encrypt e dialback) verdes
  contra a instância descartável. Três achados medidos
  viraram tickets no repo dele: burburinho#65 (handshake
  STARTTLS da 5222 com teto de 100 ms), burburinho#67
  (disco sem `from`) e burburinho#68 (cópia `received`
  de carbons no caminho de JID bare) — os dois últimos
  entram nos testes como divergência nomeada com guarda.
  Correções de bancada no mesmo ticket: a consulta de
  disco do peer agora espera a resposta na via contrária
  (stream s2s é unidirecional) e o passo C8 lê a segunda
  stanza antes de confirmar só a primeira.
- Harness descartável do Prosody (ticket #6): o primeiro
  servidor real do estágio R em `src/prosody.rs` — Prosody
  0.12.4 pinado (pacote 0.12.4-1build3, conferido a cada
  provisionamento), configurado do zero pela bancada com
  federação segura, contas de bancada e driver conforme o
  contrato; rodada c2s (C1–C8) e rodada s2s por SASL
  EXTERNAL verdes contra a instância descartável, com
  desmontagem provada, e a presença com prioridade do
  agente discriminada por uma terceira conta observadora.
- Peer s2s roteirizado (ticket #4): a outra ponta da
  federação em `src/peer/` — STARTTLS e Direct TLS, SASL
  EXTERNAL com verificador que aceita EKU serverAuth
  (regressão do burburinho#50), dialback XEP-0220 nos
  quatro papéis, certificados por cenário (Completo,
  EstiloLetsEncrypt, NaoConfiavel), caminho de
  autenticação registrado sem maquiagem e erros de
  federação nomeados.
- Agente validador c2s (ticket #3): o cliente XMPP cru do
  estágio P em `src/agente/` — leitor de XML próprio,
  SCRAM-SHA-256, STARTTLS e Direct TLS contra a CA da
  bancada, coreografia C1–C8 com erros nomeados por passo,
  MAM, carbons e SM (XEP-0198) com retomada; servidor falso
  roteirizado em processo pros testes.
- Contrato de driver (ticket #5): a trait `Driver` da SPEC-001
  em `src/driver.rs` (tipos, oito erros nomeados, máquina de
  estados), o `DriverFalso` de referência em memória
  (`src/falso.rs`) e a suíte de contrato com oito itens
  nomeados (`src/contrato.rs`), provada nos dois sentidos —
  o falso passa inteira e drivers defeituosos reprovam no
  item certo. Desenho em `docs/drivers.md`.
- SPEC-001 (ticket #2): especificação permanente do instrumento
  E2E de XMPP em `docs/spec/SPEC-001-protocolo-e2e-xmpp.md` —
  estágios P e R, contrato de driver, coreografia numerada
  c2s (C1–C8) e s2s (S1–S7), princípio descartável com CA de
  bancada e certificado estilo Let's Encrypt, proibição de
  sparring e pacote de auditoria por rodada. README aponta
  pra spec como desenho vigente.
- Inicialização do repositório em conformidade com a norma GOST v3.
- Dia Zero (ticket #1): anatomia essencial com o perfil Lilya 2.5.0
  (rust, GPL-3.0), README com o desenho v2 do instrumento E2E de
  XMPP (sem sparring, servidores descartáveis, c2s e s2s, matriz
  Prosody/ejabberd/Openfire/Burburinho com Sereno e Cochicho na
  onda 1) e o plano ticketado nos tickets #2 a #14.
