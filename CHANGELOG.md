# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- Medição MUC4–MUC8 contra o degrau 4 completo do
  Burburinho (ticket #56): a trilha
  `c2s:burburinho-muc` passa a medir no commit
  `f9d22e2f30cd98affda679b48dea41b2ef3e093d` (degrau
  inteiro, aceite burburinho#80 fechado) e as cinco
  células que estrearam `aguardando SUT` viram
  medição no fio — mensagem de grupo com reflexão e
  histórico, moderação e papéis, convites mediado e
  direto com recusa, arquivo de sala via MAM e
  occupant-id estável. Trilha 8/8 em `passa` na
  rodada `2026-12-27-muc-degrau4`, sem divergência
  medida. Métodos novos de MUC no agente validador
  e registro em `docs/muc.md`.
- Fechamento da dívida de mutação do #8 (ticket
  #48): `src/openfire.rs` avaliado nas linhas de
  unidade e lenta (161 mutantes: 136 pegos, 22
  inviáveis, 3 nomeados — o prazo de espera das
  portas e dois equivalentes provados em
  `campos_input`/`deschuncar`), com unidade nova
  pras fronteiras do cliente HTTP mínimo; e a
  família `autenticar`/`autenticar_plain` do agente
  verificada à mão contra as trilhas do Prosody
  (SCRAM) e do Openfire (PLAIN) — 6 mortos, 1
  nomeado (a guarda de `conferir_sucesso`). Os dois
  mutantes de `uso`/`main` do runner estavam
  cobertos pela avaliação integral do #28.
  Resultado permanente em `docs/openfire.md`.
- Fechamento da dívida de mutação do #7 (ticket
  #46): `src/ejabberd.rs` avaliado nas linhas de
  unidade e lenta (62 mutantes: 46 pegos, 13
  inviáveis, 3 nomeados — a conferência de imagem
  pulada, a quinta porta do sorteio e a igualdade
  do prazo de espera), com unidade nova no arquivo
  (pem, porta, logs); e `src/rodada/mod.rs` nas
  linhas rápidas (57: 48 pegos, 9 inviáveis, 0
  nomeados), com a primeira suíte de unidade do
  arquivo. As fatias de roteiro do diff do #7
  estavam cobertas pela avaliação integral do #28.
  Resultado permanente em `docs/ejabberd.md`.
- Fechamento da dívida de mutação do #10 (ticket
  #28): 204 mutantes avaliados nas quatro fatias
  que faltavam — `rodada/contrato.rs` (26: 23 pegos,
  3 inviáveis, 0 escapados, com dublês de um defeito
  só dirigindo `executar_contrato` e a régua de
  repetição do disco sob três dublês), `bin/runner.rs`
  (94: 88 pegos, 4 detectados por não-terminação e
  2 equivalentes provados no ramo inalcançável de
  `de_epoch`, extraída pura de `hoje_e_id` com datas
  discriminantes achadas por varredura), e os
  roteiros `rodada/c2s.rs` (58) e `rodada/s2s.rs`
  (26) nas linhas lenta e de unidade — com os
  escapados restantes nomeados um a um em
  `docs/runner.md` (guardas de repetição do
  handshake do burburinho#65, prosa de evidência, o
  `&&` do C8 e a prioridade do C7 no Openfire,
  provada insensível à mão). Medida de ambiente
  registrada: a linha lenta de mutação roda com
  `TMPDIR` em tmpfs dedicado, porque o diretório de
  instância sobre o overlay reprova o C5 na linha
  de base.
- Fechamento da dívida de mutação do #9 (ticket
  #25): os 73 mutantes do `src/burburinho.rs`
  atual avaliados nas linhas rápida (unidade nova
  no arquivo, com o sorteio de portas extraído pra
  `sortear_portas()`) e lenta (a rodada real do
  driver em três shards) — 57 pegos, 11 inviáveis
  e 5 escapados nomeados um a um no laudo (guarda
  de build em cache frio, quinta porta do sorteio,
  repetição por trava do `user add` e o par do
  prazo de espera das portas). Suíte completa
  verde na mesma janela.
- Fechamento da dívida de mutação do #11 (ticket
  #30): suíte de unidade do respondedor DNS com
  sondas de fio byte a byte e ciclo de vida por UDP
  cru, testes de tabela de `srv_de`/`srv_direto_de`
  e, na federação, a guarda de repetição do login,
  o predicado de caminho dos logs e o combinador
  de provas como funções nomeadas com roteiros e
  tabela-verdade. Placar medido: dns.rs 43/49
  pegos (4 escapados equivalentes provados, 2
  inviáveis); diff da federação 8/14 pegos, com a
  guarda morta à mão e 3 escapados nomeados no
  laudo (retornos de `caminho_dos_logs` e o braço
  de sucesso de `encerrar`).
- Harness descartável do Openfire (ticket #8): o
  Openfire 5.1.2 pinado (artefato oficial da Ignite
  Realtime, sha256 registrado) virou o quarto
  servidor da bancada, como imagem descartável por
  provisionamento no molde do ticket #39, com
  driver próprio (`src/openfire.rs`), suíte de
  contrato, rodada c2s (C1–C8) e rodada s2s
  EXTERNAL no pacote
  `docs/sessions/2026-12-26-openfire-estreia/` e as
  colunas dele na matriz consolidada. O setup é o
  assistente web dirigido por HTTP e as contas
  nascem pelo console; como o 5.1.2 não anuncia
  SCRAM-SHA-256, o agente ganhou PLAIN sobre TLS
  (só quando o SCRAM forte não é anunciado).
  Medidos e registrados: MAM não está no artefato
  (C6 declarado) e o carbon received não é gerado
  pra mensagem ao JID bare (C7 divergência nomeada
  com controle positivo). O restante da mutação do
  fluxo do driver ficou nomeado no ticket #48.
- Harness descartável do ejabberd (ticket #7): o
  ejabberd 23.10-1 pinado virou o terceiro servidor
  da bancada, como imagem descartável por
  provisionamento no molde do ticket #39, com
  driver próprio (`src/ejabberd.rs`), suíte de
  contrato, rodada c2s (C1–C8) e rodada s2s
  EXTERNAL verdes no pacote
  `docs/sessions/2026-12-26-ejabberd-estreia/` e as
  linhas dele atualizadas na matriz consolidada.
  A validação achou e corrigiu três prazos da
  bancada (nenhum defeito do SUT): a espera de
  elemento do caminho do disco virou laço com
  prazo total de 15 s (antes morria na primeira
  janela de leitura de 50 ms), a espera das portas
  do ejabberd subiu pra 300 s e a espera da entrega
  federada na rodada s2s dele pra 30 s. O restante
  da mutação do fluxo do driver ficou nomeado no
  ticket #46.
- Bancada conteinerizada (ticket #39): os servidores
  da bancada viraram contêineres descartáveis por
  provisionamento, sobre um podman rootless instalado
  inteiramente na home (`~/.local/podman-*/`, storage
  em `~/.local/share/containers/`). O Prosody pinado
  0.12.4-1build3 é a imagem
  `localhost/e2e-prosody:0.12.4-1build3` (versão como
  rótulo conferido no provisionar) e o Burburinho é a
  imagem `localhost/e2e-burburinho:<commit>` do
  artefato; operações internas rodam em contêiner
  descartável irmão (o ambiente recusa `setns`).
  Receitas em `scripts/instalar-conteineres-persistente.sh`
  e `scripts/construir-imagens-bancada.sh`, prova em
  `scripts/verificar-bancada-conteineres.sh`, desenho
  e limites medidos do ambiente em
  `docs/conteineres.md`. A rodada de aceite repetiu o
  placar pré-migração nas 106 células (pacotes
  `2026-12-26-pre-migracao` e `2026-12-26-pos-migracao`).
  A extração do Prosody pra home está aposentada no
  repo (driver e receita antiga fora); a remoção
  física da árvore é o passo final pós-Tranche 5.
- Régua de repetição registrada (ticket #35): a
  SPEC-001 ganha a regra permanente de contenção
  (teto de 5 tentativas, repetição só da falha de
  prazo nomeada, asserção intacta, tentativas na
  evidência, esgotamento como falha visível), e ela
  passa a valer pros dois membros medidos da
  família de prazos fixos: o passo C5 das trilhas
  c2s do Prosody e do Burburinho (cada tentativa
  refaz o passo inteiro e cobra a entrega do corpo
  daquela tentativa) e a consulta de disco da suíte
  de contrato e da trilha de contrato (só o erro de
  leitura `Timeout` repete). Rodada publicada no
  pacote `2026-12-26-c5-regua`.
- Remedição da célula C7 (ticket #37): a guarda do
  passo C7 passou a medir a forma da entrega
  (`esperar_entrega_bare` no agente) em vez de travar
  a forma divergente do burburinho#68; contra a main
  do Burburinho pós-correção (3d34b61), a célula vira
  `passa` no pacote `2026-12-26-remedicao-c7`, com a
  divergência inaugural preservada no histórico da
  matriz. A sincronização do passo ganhou a barreira
  de iq na sessão do tablet (corrida medida).
- Trilha MUC na matriz (ticket #27): a trilha
  `c2s:burburinho-muc` mede MUC1 (descoberta), MUC2
  (entrar/sair/presença) e MUC3 (persistência e
  configuração) contra o Burburinho descartável no
  commit do degrau 4 (c2f3d02, via a sobreposição do
  driver, sem mexer no pino das outras trilhas);
  MUC4–MUC8 estreiam `aguardando SUT` com gate nos
  burburinho#75–#79. Cadastro em `docs/muc.md`,
  estreia no pacote `2026-12-26-muc-burburinho`.
- Trilhas de ProtoXEPs como cenários da matriz
  (ticket #24): o cadastro de `docs/xeps.md` vira
  dado do instrumento (`src/rodada/censo.rs`) nas
  trilhas `c2s:burburinho-protoxeps` e
  `c2s:cochicho-protoxeps` — 19 linhas do servidor
  em `sem implementação` (burburinho#43–#49) e 19 do
  cliente em `aguardando SUT` (lauda#283–#287, gate
  no harness do #12), estreando na matriz pelo
  pacote `2026-12-26-censo-protoxeps`. O placar da
  rodada passou a listar as funções fora da
  coreografia canônica.
- Matriz consolidada viva (ticket #23): o runner
  regenera `docs/matriz-consolidada.md` a cada pacote
  novo em `docs/sessions/`, com visão atual e histórico
  sem reescrever placares antigos, e `Resultado` ganha
  os estados `sem implementação`, `aguardando SUT` e
  `não se aplica` do ADENDO-001. No mesmo ciclo, o
  Prosody pinado virou instalação persistente na home
  (`scripts/instalar-prosody-persistente.sh`), fora do
  alcance da restauração de pacotes da VM.
- Adendo de trilhas e matriz consolidada (ticket #22):
  o ADENDO-001 à SPEC-001 define a chave completa de
  uma trilha, os estados fechados de uma célula —
  incluindo `sem implementação` e `aguardando SUT`, sem
  transformar ausência em falha — e a consolidação em
  visão atual e histórico, sem reescrever placares ou
  pacotes antigos. O adendo também fixa as regras das
  linhas de XEP/ProtoXEP e os códigos `MUC1`–`MUC8`
  da família de salas.
- Rodada inaugural (ticket #11): as trilhas
  `s2s:federacao` e `s2s:federacao-le` põem Prosody e
  Burburinho pra federar entre si como sistemas sob
  teste, nos dois sentidos — disco (S1), mensagem com
  SASL EXTERNAL (S2), presença cruzada sem vazamento
  antes do aceite (S3) e a mesma federação com
  certificados estilo Let's Encrypt dos dois lados
  (S4). O DNS da rodada é compartilhado
  (`src/dns.rs`): uma tabela e um respondedor pros
  dois SUTs; o Prosody, cujo resolvedor libunbound
  sintetiza NXDOMAIN pros TLDs de uso especial,
  recebe o SRV do remoto por `local-data` na config
  da instância e a federação anda pela via de TLS
  direto (a saída STARTTLS dele não manda SNI). O
  pacote da rodada inaugural está em
  `docs/sessions/2026-12-25-inaugural/` — matriz
  completa, única célula fora do "passa" é o C7 do
  Burburinho como divergência nomeada
  (burburinho#68).
- Runner de comando único e pacote de auditoria em
  matriz (ticket #10): o binário `runner` seleciona as
  trilhas (`--trilha`), roda a rodada inteira contra
  servidores descartáveis, para na primeira falha
  desmontando tudo, e deixa o pacote em
  `docs/sessions/<data>-<id>/` — `placar.md` com a
  matriz trilhas × funções (cada célula marcada por via
  c2s/s2s/contrato e resultado: passa, falha,
  divergência nomeada com ticket, não suportado, não
  executado), `transcript.md` e `artifacts/` por trilha.
  A coreografia virou biblioteca (`src/rodada/`): as
  trilhas de contrato, c2s e s2s são roteiros que os
  testes dos drivers e o binário executam igual. É o
  formato em que as trilhas seguintes (matriz de
  servidores, XEPs) entram, nos moldes do e2e de
  ActivityPub.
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
