# O Cochicho como cliente sob teste (ticket #12)

O Cochicho entra na matriz como cliente c2s sob
teste, nos moldes do ADENDO-001: medido contra
servidor descartável, nunca contra o servidor real.
Este documento registra o que o cliente é na versão
medida, como o harness o dirige e o estado de
estreia de cada linha — sem maquiagem: o que não
existe na versão pinada estreia nomeado, não medido.

## O que o Cochicho é na versão medida

Conferido na fonte em 2026-12-26. A versão sob
teste é a `main` do `lumen/lauda`, commit
`446499999e525633f2a0cd56d4aac3daa74f4850` — o
commit é o pino deste harness
(`E2E_COCHICHO_COMMIT` sobrepõe, como nos outros
drivers).

Nessa versão, o `cochicho-core` é a **porta de
transporte** do modo direto (lauda#269, fechado):
a trait `TransporteXmpp` sobre WebSocket RFC 7395 —
framing, abertura de stream, SASL SCRAM (SHA-256
ou SHA-1), bind, e o handshake de retomada SM
executado no `conectar`, com as nonzas de SM
entregues tipadas ao motor. O transporte é cano
declarado: quem conta stanza, enfileira e decide é
o motor — e o motor de aplicação da spec de desenho
do Lauda (`docs/dev/cochicho-core.md`, §3.1: roster,
MAM, carbons, MUC, bookmarks como lógica do cliente)
**não tem ticket nem código** hoje.

O device OMEMO local é o lauda#270, **aberto**, com
o PR lauda#282 (head `aec1333`) **não mergeado**:
na `main` medida não há módulo `omemo` no
`cochicho-core` — a lógica de devicelist/bundle via
PEP mora só na branch daquele PR.

E nenhuma `FabricaCanal` nativa existe no repo do
Lauda: a costura de canal (`canal.rs`) foi desenhada
pra plataforma prover o WebSocket — no navegador,
via web-sys pela casca; fora dele, "um cliente
nativo que mora fora do núcleo". Esse cliente
nativo é o que este harness escreve.

## O harness

- **`clientes/cochicho/ponta/`** — a ponta nativa
  (a casca de bancada do núcleo): crate própria,
  fora da árvore do SUT, que depende do
  `cochicho-core` por caminho pra árvore clonada no
  cache. Implementa `FabricaCanal`/`CanalMensagens`
  nativos — TCP + rustls confiando na CA da bancada
  + WebSocket (tungstenite) com subprotocolo `xmpp` —
  e dirige os futuros do transporte com um executor
  mínimo: o canal bloqueia por dentro, cada sessão
  vive numa thread dona do transporte, e um prazo
  estourado na espera vira resposta nomeada, não
  travamento. A ponta fala com o runner por um
  protocolo de linhas em stdin/stdout
  (`CONECTAR`/`ENVIAR`/`PROXIMO`/`FECHAR`, cargas
  XML em base64): é a forma de dirigir um cliente
  externo sem acoplar o instrumento ao processo
  dele.
- **`src/cochicho.rs`** — o preparo do artefato e a
  sessão: localiza a fonte do Lauda
  (`E2E_LAUDA_SRC`, clone irmão ou caminho da
  fábrica), clona `--local` pro cache da bancada
  (só objetos commitados — a árvore viva não é
  tocada), faz checkout do commit pinado, copia a
  ponta pra árvore de construção e compila,
  reaproveitando o cache por commit — o mesmo
  desenho do driver do Burburinho. A
  `SessaoCochicho` é o processo filho + o protocolo
  de linhas; a desmontagem mata o processo e confere
  a morte.
- **O Prosody descartável ganha a via WebSocket:**
  quando o manifesto do pedido declara a capacidade
  `websocket`, o driver sobe `mod_websocket` numa
  porta https própria, com o certificado da
  instância, e `Enderecos` ganha o campo
  `c2s_websocket`. A suíte de contrato confere a
  porta quando a capacidade é declarada — sem
  declaração, a rodada não cobra a via, como manda
  a SPEC-001.

## As trilhas e o estado de estreia

### `c2s:cochicho×prosody` — estágio R, a medição

Contra o Prosody descartável com WebSocket, com o
agente validador de contraparte (o `bob` da
coreografia):

- **C1 — medido**, na variante WebSocket do login:
  framing RFC 7395, SCRAM-SHA-256 e bind **pelo
  transporte do Cochicho**. Não há STARTTLS nesta
  via — o TLS é o do `wss`, contra a CA da bancada,
  com o nome do domínio conferido. A variante faz
  parte da chave da célula.
- **C3–C8 — medidos**, com as stanzas da coreografia
  compostas pelo harness **através da porta de
  transporte** (presença, roster, mensagem, MAM,
  carbons, `<enable/>` de SM). O que está sob teste
  é o transporte e a negociação de sessão do
  Cochicho contra o servidor real descartável —
  inclusive o C8, cuja retomada é executada pelo
  próprio transporte no `conectar`. A ressalva é
  parte do registro: o motor de aplicação que
  comporia essas stanzas em produção ainda não
  existe no núcleo, então a célula mede o cliente
  que existe, não o que a spec de desenho promete.
- **C2 — `não suportado (declarado)`:** o núcleo só
  tem transporte WebSocket (spec de desenho do
  Lauda, §5; `lib.rs` do core). Login por Direct
  TLS em socket cru não é capacidade deste cliente.

#### Régua medida do C3 e do C8 (diagnóstico do #12)

Três fatos do fio, medidos com rodada viva e o
WebSocket da sessão gravado, viram régua permanente
desta trilha:

- **Presença inicial da contraparte:** sem ela o
  recurso não é disponível e o servidor não entrega
  presença nem mensagem pro JID bare (RFC 6121). O
  `bob` anuncia logo após conectar, como nas trilhas
  do agente — sem isso o C3 morre no prazo com o
  subscribe sem destino.
- **`subscribed` não é retransmitido:** o Prosody
  processa a aprovação como mudança de estado e o
  efeito visível pra quem pediu é a presença do
  contato e o `subscribe` de volta dele. Esperar o
  stanza `subscribed` literal é régua errada; a
  desta trilha é a das trilhas do agente.
- **O `<r/>` depois do reenvio não é cópia:** na
  retomada do C8, reenviada a stanza não confirmada,
  o servidor pede um ack novo pra ressincronizar o
  contador (XEP-0198). A janela final do cenário
  aceita as nonzas de SM e só reprova se chegar
  outra stanza. A prova foi uma sonda de três
  voltas (Cochicho com queda imediata, Cochicho com
  barreira de iq, controle com o agente validador):
  nas três, exatamente uma reenviada.

### `c2s:cochicho×burburinho` — sem transporte comum

- **C1 — `não suportado (declarado)`:** o Burburinho
  declara BOSH/WebSocket **no horizonte**
  (`docs/desenho.md` dele, decisão 5 — nem v1, nem
  descartado) e o Cochicho só fala WebSocket: não há
  transporte comum entre os dois na versão medida.
  A declaração dos dois lados é a evidência.
- **C2–C8 — `não executado`:** a trilha para na
  pré-condição do C1; o motivo fica no pacote.

### `c2s:cochicho-via-sereno` — aguardando o bouncer

- **C1–C8 — `aguardando SUT`:** no modo via Sereno
  quem cifra e segura a sessão é o bouncer. Gate
  nomeado: o harness do Sereno (ticket #13) e a
  implementação do bouncer (sereno#8, sereno#9).
  A rodada do par é o ticket #14.

O registro da proibição de bancada de rotina ao
vivo (que vale pros dois SUTs) mora em
`docs/sereno.md`; a rodada de aceite do par está
em `docs/aceite-sereno-cochicho.md`.

### `c2s:cochicho-protoxeps` — o censo muda de estado

O censo do cliente (ticket #24) marcava as 19
linhas `aguardando SUT` porque o harness não
existia. Ele existe a partir deste ticket — e a
ausência passa a ser do cliente na versão medida:
as linhas viram **`sem implementação`**, com a
fonte nomeada (nenhum namespace da leva no
`cochicho-core` do commit pinado; lauda#283–#287
abertos). A rodada deste ticket republica o censo
e a matriz atualiza pelo histórico.

## A família OMEMO do cliente

Linhas novas, pela asserção observável (ADENDO-001,
§5), com os cenários desenhados:

| Código | Função observável | Cenário |
|---|---|---|
| `OM1` | Publicar a própria devicelist via PEP | As duas fixtures do comentário 25787 deste ticket: publicação contra nó com config herdada (recusa com `conflict` → republica sem publish-options) e leitura de devicelist com item de id arbitrário |
| `OM2` | Ler devicelist e bundles de um contato | A conta-contraparte publica devicelist e bundle; o cliente lê e endereça a sessão |
| `OM3` | Sessão OMEMO estabelecida, mensagem cifrada ponta a ponta | Dois devices, fan-out próprio conferido no fio cifrado |

Estreia das três: **`sem implementação`** na versão
pinada — a fonte é a conferência acima (main sem
módulo `omemo`; lauda#270 aberto, PR lauda#282 não
mergeado). O item de aceite do ticket que pede a
sessão OMEMO local estabelecida **não é atendido
nesta entrega** e fica nomeado aqui e no laudo:
quando o lauda#270 mergear, rodada nova mede OM1–OM3
e as fixtures do OM1 viram cenário executado, com o
placar antigo como régua.

## Desmontagem

A rodada desmonta tudo e prova: os processos da
ponta mortos (conferido por pid), a instância do
Prosody desmontada pela prova do driver dela, e o
diretório da rodada apagado. O cache do artefato
(clone + build por commit) é da bancada e sobrevive
à rodada, como o do Burburinho — não é estado do
SUT, é ferramental.
