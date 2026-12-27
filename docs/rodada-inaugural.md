# Rodada inaugural (ticket #11) — desenho

A primeira rodada de verdade do instrumento, na régua
do runner do #10: é o aceite do conjunto (agente, peer,
drivers, harnesses e runner), não de uma peça só. O
placar sai em matriz, com as coreografias C1–C8 e
S1–S7 como linhas de função inaugurais — o formato em
que as trilhas seguintes (matriz de servidores, XEPs)
entram.

## A rodada

Uma execução do binário `runner` com cinco trilhas,
tudo descartável:

- `contrato:falso` — a trilha de referência do
  contrato, sem servidor.
- `c2s:prosody` e `c2s:burburinho` — as trilhas do #10.
- `s2s:federacao` — Burburinho × Prosody federando de
  verdade (desenho abaixo).
- `s2s:federacao-le` — o mesmo par com certificados
  estilo Let's Encrypt (S4).

O pacote da rodada fica em `docs/sessions/` com a
data e o id da execução, e o resumo vai pro laudo do
ticket. Divergência já ticketada (burburinho#65, #67,
#68) entra como divergência nomeada; falha nova vira
ticket nomeado no repo dono e para a rodada.

## A lacuna de bancada: federação SUT×SUT

Até aqui, toda federação medida foi SUT × peer
roteirizado: o peer é código da casa, conhece as
portas por dentro e dispensa DNS. Entre dois SUTs de
verdade, cada um precisa **encontrar** o outro pelo
mecanismo real — DNS SRV — e **confiar** no
certificado do outro pela mesma âncora. Três peças
fecham a lacuna, todas neste repo:

1. **DNS de bancada compartilhado** (`src/dns.rs`).
   O respondedor que hoje vive dentro do driver do
   Burburinho (tabela SRV/A + UDP 127.0.0.1:53) vira
   componente da bancada: a rodada cria **uma**
   tabela e **um** respondedor; os dois drivers
   registram nela os próprios SRV/A ao provisionar.
   Um respondedor só por rodada — com
   `SO_REUSEADDR`, dois respondedores na porta 53
   dividiriam as consultas entre tabelas diferentes.
2. **O DNS do Prosody é o libunbound — e ele não
   lê a bancada pelo resolv.conf.** O desenho
   original (bind-montar o `resolv.conf` no
   namespace dele, como no Burburinho) foi medido e
   caiu: o resolvedor do Prosody 0.12 é o libunbound,
   que **sintetiza NXDOMAIN local pros TLDs de uso
   especial (`.test`, `.invalid`) antes de qualquer
   consulta** — nem o nameserver da bancada no
   resolv.conf nem forward explícito mudam isso
   (provado com o lunbound isolado, sonda no
   respondedor e o debug do daemon). O que passa é
   o mecanismo do próprio unbound: **`local-data`
   vence a zona embutida** pelo casamento mais
   longo, e o A do alvo vem do arquivo de hosts da
   bancada (`hoststxt`, que o unbound lê como
   local-data). Então o driver do Prosody, no modo
   DNS, registra o próprio `_xmpp-server` na tabela
   da rodada e escreve na config da instância a
   seção `unbound` com o SRV do remoto em
   `local-data` e o hosts da bancada. Dois detalhes
   medidos no caminho: (a) o `local-data` tem um
   slot por chave nas opções do lunbound — e o slot
   vai pro `_xmpps-server` (TLS direto), porque a
   saída s2s por STARTTLS do Prosody 0.12 **não
   manda SNI** (só a de TLS direto manda), e sem SNI
   o Burburinho não resolve o certificado dele —
   a federação anda pela via de TLS direto
   (XEP-0368), que a cadeia de resolução do Prosody
   já prefere; (b) sem presença inicial anunciada, o
   Burburinho não entrega mensagem de JID bare pra
   sessão — os agentes da rodada anunciam presença
   ao conectar, como cliente de verdade. Sem o modo
   DNS, o driver não muda em nada.
3. **Âncora única.** Os dois drivers nascem
   `da_rede` sobre a mesma `Rede` da rodada: os
   certificados dos dois lados saem da mesma CA, que
   é a loja de confiança dos dois (Prosody pelo
   `cafile` da config, Burburinho pelo
   `SSL_CERT_FILE`). Com `s2s_secure_auth` ligado no
   Prosody e certificado confiável dos dois lados, a
   via é EXTERNAL — e o caminho fica registrado a
   partir dos logs dos dois lados, sem maquiagem
   (régua do S2 da SPEC-001: se cair pra dialback,
   escreve-se dialback).

O Burburinho em modo compartilhado registra o
próprio SRV na tabela ao provisionar e **não** sobe
respondedor próprio; fora do modo, os dois drivers
ficam exatamente como estão (a suíte e as rodadas
existentes são a prova).

## As trilhas de federação

Domínios e contas da SPEC-001: Prosody é
`alfa.test` (alice), Burburinho é `beta.test`
(carol). Agente validador dos dois lados, cada um
pela c2s do seu servidor.

`s2s:federacao` (cenário CA de bancada):

- **S1 — descoberta nos dois sentidos.** O agente de
  um lado lê o `disco#info` e o `disco#items` do
  domínio do outro **pela via s2s** (iq endereçado ao
  domínio remoto, roteado pelo servidor local). Peça
  nova do agente: `consultar_disco_dominio`, que
  devolve os dois XML crus pra célula conferir
  identidade e capacidades. 
- **S2 — EXTERNAL + mensagem ida e volta.** Alice
  escreve pra carol e a resposta volta, com o `from`
  certo nas duas pontas; o caminho de autenticação
  lido dos logs entra na evidência.
- **S3 — presença cruzada.** Assinatura nos dois
  sentidos com a régua inteira: antes do aceite, a
  presença **não** vaza (a outra ponta espera no
  prazo curto e não recebe); depois do aceite, a
  presença cruza nos dois sentidos.

`s2s:federacao-le` (cenário estilo Let's Encrypt nos
dois lados):

- **S4 — o mesmo que S2, com a variante
  só-`serverAuth`.** Os dois lados apresentam a
  folha estilo Let's Encrypt da CA da rodada; a via
  tem que estabelecer por EXTERNAL do mesmo jeito —
  exigir `clientAuth` é o defeito do burburinho#50.

## Resultado da rodada

Rodada executada pelo runner em 2026-12-25, pacote
em `docs/sessions/2026-12-25-inaugural/`, exit 0:
contrato 8/8; c2s Prosody C1–C8 passa; c2s
Burburinho C1–C6 e C8 passa, C7 como divergência
nomeada (burburinho#68); s2s federação S1/S2/S3
passa; s2s federação-LE S4 passa. Nenhuma falha
nova — as divergências são as já ticketadas
(burburinho#65, #67, #68).

## Mutação do diff (fase 7)

Fatia avaliada: `src/dns.rs` + `src/rodada/federacao.rs`
(74 mutantes, testes de cobertura `--test federacao
--test runner --skip rodada_real`): **36 pegos, 10
inviáveis, 28 escapados nomeados** — todos de
famílias já conhecidas desta bancada: (a) predicados
e fronteiras do formato de fio do respondedor DNS
(`src/dns.rs:218,237,243,244,262,274,282`), que os
resolvedores reais dos dois SUTs toleram; (b) o
caminho de contingência `srv_de` (fallback pro
`_xmpp-server`), não exercitado quando o SRV de TLS
direto existe, e o ciclo de vida do respondedor
(`parar`/Drop), não observado pelos testes; (c) a
guarda de repetição do login do Burburinho em
`conectar_burburinho` (`federacao.rs:77,80`), que só
dispara na corrida do burburinho#65; (d) o `||` de
`caminho_dos_logs` e o `&&` de `encerrar`
(`federacao.rs:171,223`), cobertos pelo desenho de
evidência com contingência. O restante do diff
(agente, drivers, runner) segue a dívida de mutação
já registrada pros tickets anteriores.

### Fechamento da dívida (#30) — desenho

A dívida dos 28 escapados se fecha por família, com
teste determinístico na linha rápida (o aceite do
ticket #30):

- **(a) Formato de fio:** suíte de unidade do
  respondedor com pacotes montados à mão e
  conferência byte a byte da resposta (id, flags,
  rcode, contagens, eco da pergunta, TTL e o rdata
  SRV em formato de fio), incluindo os pacotes
  truncados e o ponteiro de compressão na pergunta.
- **(b) Contingência e ciclo de vida:** `srv_de` e
  `srv_direto_de` exercitados sem SRV de TLS direto
  registrado e com ele; o respondedor observado por
  UDP cru antes e depois de `parar` e do Drop.
- **(c) Guarda de repetição:** o laço de
  `conectar_burburinho` sobre uma função de conexão
  injetável, com roteiros de falha de handshake,
  falha de outra natureza e sucesso após repetições.
- **(d) Evidência com contingência:** o predicado de
  `caminho_dos_logs` e o combinador de provas de
  `encerrar` com tabela-verdade em unidade.

Equivalências que sobrevivam à medição voltam
nomeadas no laudo do #30, com a justificativa.

### Fechamento da dívida (#30) — resultado

Medido em 2026-12-27, na janela quieta da
madrugada: `src/dns.rs` inteiro, 49 mutantes — 43
pegos (41 pela corrida, 2 pelos testes
discriminantes dos disjuntos de `conhecido`,
verificados à mão), 2 inviáveis e 4 escapados
equivalentes provados: `TabelaDns::nova`→`Default`
(a função É o default), a fronteira de 12 bytes
(`<`→`==`/`<=`: o None cedo e o None do fim da
análise são o mesmo observável) e `|`→`^` nas
flags (rcode 0 ou 3, bits disjuntos de `0x8180`).
No diff da federação, 14 mutantes — 8 pegos, 3
inviáveis e 3 escapados nomeados (os retornos
inteiros de `caminho_dos_logs`, prosa de evidência
sem portão, e a deleção do braço de sucesso de
`encerrar`, só alcançável pela linha lenta); a
guarda de repetição, que o diff não regenerou,
teve `<`→`<=`, `<`→`==` e `&&`→`||` mortos à mão
pelos roteiros. As famílias (a)–(d) estão fechadas.

## Fora desta rodada, nomeado

- S5, S6 e S7 contra SUT×SUT (a rodada com o peer já
  os cobre contra cada SUT; entre SUTs ficam pra
  expansão da matriz, ticket próprio).
- ejabberd e Openfire (#7, #8), Sereno e Cochicho
  (#12–#14): trilhas seguintes da mesma matriz.
- A volta do S4 (só um lado em estilo LE por vez) e
  demais combinações de certificado: expansão da
  matriz, não rodada inaugural.
