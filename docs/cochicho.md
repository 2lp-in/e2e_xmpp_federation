# O Cochicho como cliente sob teste (ticket #12)

O Cochicho entra na matriz como cliente c2s sob
teste, nos moldes do ADENDO-001: medido contra
servidor descartável, nunca contra o servidor real.
Este documento registra o que o cliente é na versão
medida, como o harness o dirige e o estado de
estreia de cada linha — sem maquiagem: o que não
existe na versão pinada estreia nomeado, não medido.

## O que o Cochicho é na versão medida

Conferido na fonte em 2026-12-26 e de novo em
2026-12-27 (ticket #57). A versão sob teste é a
`main` do `lumen/lauda`, commit
`e822966e901e31bed95519e904ab4404f27c927f` — o
commit é o pino deste harness
(`E2E_COCHICHO_COMMIT` sobrepõe, como nos outros
drivers). O pino anterior era
`446499999e525633f2a0cd56d4aac3daa74f4850` (medição
do #12, 2026-12-26).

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

O device OMEMO local (lauda#270, **fechado**; PR
lauda#282 mergeado) está na `main` medida:
`cochicho-core/src/omemo/` traz o `DispositivoOmemo`
(identidade, sessões X3DH, fan-out com cobertura,
decifragem com recusas nomeadas), o `pep` com as
formas de stanza do perfil legado e o
`StoreMemoria`. Na medição do #12 ele não existia
na main — era a branch do PR lauda#282.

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

Estreia das três (2026-12-26, #12): **`sem
implementação`** na versão então pinada — a fonte
era a conferência acima (main sem módulo `omemo`;
lauda#270 aberto, PR lauda#282 não mergeado).

**Medição do #57 (2026-12-27, pino `e822966`): as
três passam**, dirigidas pela ponta (os comandos
OMEMO da seção seguinte), com as duas fixtures do
OM1 executadas: o publish da devicelist da alice
tomou o caminho do `conflict` (nó pré-criado com
publish-options divergentes) e pousou republicando
sem opções — bundle `com-opcoes`; e a leitura da
devicelist do bob funcionou com o item sob id
arbitrário. OM2 abriu a sessão X3DH da alice pelo
bundle lido (nenhum device sem sessão) e OM3
cifrou, mostrou só o `<encrypted>` no fio e
decifrou o texto idêntico na ponta do bob, com a
cobertura nomeando o device dele. Três achados de
bancada viraram régua: (1) PEP no Prosody da
bancada é capacidade declarada (`pep` no pedido; a
lista de módulos do driver é fechada e sem
`mod_pep` o publish é `service-unavailable`); (2) o
iq de publish PEP vai endereçado ao JID bare da
própria conta — sem destino ele cai no servidor,
que não tem pubsub; (3) a ponta da contraparte se
anuncia com presença de prioridade 10, senão a
entrega pro JID bare não cai nela (a régua do C3).

## Medição OM1–OM3 (ticket #57, desenho de 2026-12-27)

O gate abriu: lauda#270 fechou, o PR lauda#282 foi
mergeado e `cochicho-core/src/omemo/` está na `main`
do Lauda em `e822966e901e31bed95519e904ab4404f27c927f`.
O pino do harness sobe pra esse commit e a família
OMEMO ganha cenários executáveis. O que o núcleo
entrega, conferido na fonte desse commit:

- `omemo::DispositivoOmemo` — o device local sobre
  um `OmemoStore` (o núcleo entrega o `StoreMemoria`
  em memória): `bundle_proprio()`,
  `registrar_devicelist()`, `registrar_bundle()`
  (abre a sessão X3DH), `dispositivos_conhecidos()`,
  `dispositivos_sem_sessao()`, `cifrar()` com
  cobertura de fan-out e `decifrar()` com recusas
  nomeadas por estágio.
- `omemo::pep` — as formas de stanza PEP do perfil
  **legado** (XEP-0384 0.3.0, namespace
  `eu.siacs.conversations.axolotl`): montar o publish
  da devicelist e do bundle (com e sem
  publish-options), pedir os items de um nó **sem
  filtro por id**, extrair o payload do item presente
  qualquer que seja o id dele (vale o mais recente) e
  classificar o erro de publish (`conflict`,
  `precondition-not-met`, outra condition). Quem
  embrulha em `<iq>`, correlaciona por id e fala no
  fio é a casca — aqui, a ponta.

### A ponta ganha os comandos OMEMO

O device vive na thread dona da sessão, criado sob
demanda sobre o `StoreMemoria`, e o protocolo de
linhas ganha (respostas `OK …`/`ERRO …` como as
demais; cargas XML e texto em base64):

- `OMEMO_INICIAR` → `OK <device_id>`: abre o device
  da conta da sessão (`DispositivoOmemo::abrir` com
  o JID bare dela, sem id fixo, store em memória).
- `OMEMO_PUBLICAR` → publica a devicelist com o
  próprio id e em seguida o bundle próprio, cada um
  pelo publish do `pep` embrulhado em `<iq type=set>`
  pela ponta, esperando o resultado pelo id. Erro de
  publish classificado pelo `pep::erro_de_publicacao`:
  `conflict` ou `precondition-not-met` republicam
  **sem** publish-options (a forma sem opções do
  `pep`); outra condition é erro nomeado do cenário.
- `OMEMO_LER <jid>` → pede os items do nó devicelist
  do contato (`pep::pedir_items`, sem filtro),
  extrai o payload (`pep::extrair_payload`) e
  registra no device; pra cada id conhecido, pede o
  nó de bundle daquele device, extrai e registra
  (abrindo a sessão). Responde
  `OK <ids> <ids-com-sessao>`.
- `OMEMO_CIFRAR <jid> <id-msg> <texto-b64>` →
  `OK <stanza-b64> <cobertura-contato-csv>`: a stanza
  `<message>` que o `cifrar` do núcleo devolve, sem
  passar pelo fio — quem envia é o roteiro, pelo
  `ENVIAR` de sempre, pra o fio ser observado fora
  do device.
- `OMEMO_DECIFRAR <jid> <xml-b64>` →
  `OK <texto-b64>`: o `decifrar` do núcleo sobre a
  stanza recebida; recusa do núcleo vira `ERRO` com
  o estágio nomeado dele.

O harness (`src/cochicho.rs`) expõe os cinco como
métodos da `SessaoCochicho`, com os retornos já
decodificados.

### Os cenários (trilha `c2s:cochicho×prosody`)

Depois do C8, com a alice e o bob da coreografia —
o bob ganha uma **segunda sessão, a ponta dele**
(recurso `omemo`), que é o device OMEMO da
contraparte; o agente validador segue de testemunha
no fio:

- **OM1** — a ponta da alice inicia o device e
  publica devicelist e bundle. Fixture do conflito:
  antes do publish, o agente entra **como alice**
  (segundo recurso) e cria o nó devicelist com
  publish-options divergentes (`max_items` diverso
  do da forma do núcleo) — o publish da ponta recebe
  `conflict` e só pousa republicando sem opções, e é
  esse caminho que a célula mede. A prova é a
  leitura por terceiro: o agente, como bob, pede os
  items dos dois nós da alice e confere no fio o id
  de device da ponta na devicelist e um `<bundle>`
  com `identityKey` no nó de bundle.
- **OM2** — a ponta do bob publica a dele; o agente,
  como bob, republica a devicelist dele com o item
  sob um **id arbitrário** (a segunda fixture do
  OM1: leitura não pode filtrar por `current`). A
  ponta da alice lê o bob pelo `OMEMO_LER`: a célula
  confere que os ids lidos são os do device da ponta
  do bob e que **nenhum** device conhecido ficou sem
  sessão (o bundle registrado abriu a sessão X3DH).
- **OM3** — a ponta da alice cifra um texto pro bob:
  a stanza observada no fio tem `<encrypted>` no
  namespace legado, `<key>` pro device do bob e
  **nenhum** `<body>` com o texto em claro; a ponta
  do bob decifra a stanza recebida e devolve o texto
  idêntico. A cobertura da cifra nomeia o device do
  bob entre os que receberam chave.

Se um passo entregar menos que o cenário (recusa
nomeada do núcleo, sessão que não abre), a célula
mede a fatia entregue e o restante fica nomeado com
a evidência — defeito medido no núcleo vira ticket
no Lauda, nunca conserto aqui.

## Desmontagem

A rodada desmonta tudo e prova: os processos da
ponta mortos (conferido por pid), a instância do
Prosody desmontada pela prova do driver dela, e o
diretório da rodada apagado. O cache do artefato
(clone + build por commit) é da bancada e sobrevive
à rodada, como o do Burburinho — não é estado do
SUT, é ferramental.
