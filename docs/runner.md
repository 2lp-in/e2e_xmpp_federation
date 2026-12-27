# Runner: o comando único e o pacote de auditoria em matriz

Desenho do ticket #10: o comando que opera o instrumento
inteiro e o formato do pacote que cada rodada deixa. A
SPEC-001 define o pacote (`docs/sessions/<data>-<id>/`
com `placar.md`, `transcript.md` e `artifacts/`); a
diretriz da Lumen de 2026-12-25 define a **forma** do
placar: uma **matriz** — trilhas × funções — porque é
dela que as rodadas seguintes (matriz de servidores,
trilhas de XEP) vão se pendurar. Este documento amarra
as duas coisas: o placar da SPEC-001, desenhado como
matriz desde o nascimento.

## Os conceitos

- **Função:** um passo nomeado da coreografia — `C1`–`C8`
  (c2s) e `S1`–`S7` (s2s) da SPEC-001 — ou, na trilha de
  contrato, um item da suíte de contrato do #5.
- **Trilha:** uma coluna da matriz: um sistema sob teste
  numa via — `c2s:prosody`, `c2s:burburinho`,
  `s2s:burburinho×peer`, `contrato:falso`. Trilha nova
  (outro servidor, uma XEP, Sereno/Cochicho) entra como
  coluna nova, sem mudar o formato.
- **Célula:** o resultado de uma função numa trilha:
  `passa`, `falha` (com ponteiro pra evidência),
  `divergência nomeada` (com o ticket), `não suportado
  (declarado)` (capacidade que o manifesto do driver
  não declara — nunca reprovação silenciosa) ou `—`
  (a função não se aplica àquela trilha). A célula
  carrega a via no nome da trilha e no bloco de
  evidência da função.

## O pacote de auditoria

`docs/sessions/<AAAA-MM-DD>-<id>/`:

- `placar.md` — a matriz: linhas = funções (na ordem da
  coreografia), colunas = trilhas executadas; abaixo da
  tabela, um bloco por trilha com o resultado de cada
  função e a evidência curta (a stanza, o erro nomeado,
  o número de tentativas do C1, o caminho de
  autenticação de cada cenário s2s).
- `transcript.md` — a narrativa: matriz pedida (a linha
  de comando), versão/commit de cada SUT (Prosody
  pinado, commit do Burburinho, digest quando houver),
  cenário de certificado de cada par s2s, decisões
  tomadas durante a execução e onde a rodada parou, se
  parou.
- `artifacts/` — por trilha: os logs do SUT desde o
  provisionar, o anúncio disco cru lido e a prova de
  desmontagem.

Rodada sem pacote não aconteceu — inclusive a rodada
vermelha: o pacote sai também quando a rodada para no
meio, marcando as funções não executadas como
`não executado (rodada parada em <função>)`.

## A matriz consolidada (ticket #23)

O ADENDO-001 à SPEC-001 define a matriz consolidada; o
runner a mantém em `docs/matriz-consolidada.md` sempre
que escreve um pacote novo.

A consolidação é uma leitura dos pacotes publicados em
`docs/sessions/`, nunca da memória de uma execução:

1. cada diretório de rodada com `placar.md` é lido na
   ordem do nome (`<data>-<id>`);
2. os blocos por trilha do placar viram entradas do
   histórico — uma por função medida, com data, pacote,
   SUT declarado, via, estado e evidência;
3. a visão atual agrupa as entradas por função ×
   trilha e aponta para a medição mais recente;
4. importar o mesmo pacote de novo produz o mesmo
   arquivo, sem duplicar o histórico;
5. nenhum pacote em `docs/sessions/` é alterado pela
   consolidação.

Os estados novos do ADENDO-001 entram no mesmo tipo de
resultado das trilhas: `sem implementação` e
`aguardando SUT` são censos nomeados, não falhas; e
`não se aplica` é uma razão estrutural, não ausência de
suporte. Uma divergência só é consolidada com o ticket
que já vem no rótulo da célula do placar.

A rodada inaugural é a semente: quando a primeira
consolidação rodar, o pacote
`docs/sessions/2026-12-25-inaugural/` entra inteiro no
histórico antes das rodadas novas, sem ser reescrito.

## O comando

Binário `runner` deste repo:

```
runner --trilha c2s:prosody --trilha c2s:burburinho \
       --trilha s2s:burburinho --saida docs/sessions
```

- Trilhas aceitas nesta entrega: `contrato:falso`,
  `c2s:prosody`, `c2s:burburinho`, `s2s:prosody`,
  `s2s:burburinho` (s2s sempre contra o peer
  roteirizado; SUT×SUT é a rodada inaugural, #11).
  Sem `--trilha`, roda `contrato:falso` (a demonstração
  sem servidor nenhum).
- A rodada **para na primeira falha** (função com
  resultado `falha`): desmonta tudo o que subiu, gera
  o pacote e sai com código **1**. Divergência nomeada
  e `não suportado (declarado)` não param a rodada —
  são resultado registrado, não vermelho novo. Sem
  falha: código **0**. Erro de uso/seleção: código
  **2**, sem pacote.
- O runner não aceita endereço nem domínio fora da
  bancada: os alvos nascem dos drivers, com os domínios
  `.test` de sempre. Não há parâmetro de alvo livre.

## A coreografia como biblioteca

As rodadas que hoje vivem nos testes (`tests/prosody.rs`,
`tests/burburinho.rs`) sobem pra biblioteca
(`src/rodada/`), devolvendo resultado por função em vez
de pânico por asserção:

- `rodada::c2s` — os passos C1–C8 contra um driver real,
  com a fábrica de conexões do agente fornecida pela
  trilha (a do Burburinho registra tentativas e repete
  só a falha de handshake do burburinho#65; a do
  Prosody é direta). Os pontos de divergência conhecida
  devolvem `DivergenciaNomeada` com o ticket: o C7 de
  chegada do Burburinho (burburinho#68) — conferido
  pela mesma guarda dos testes.
- `rodada::s2s` — os passos S1, S2, S4 e S6 contra o
  peer roteirizado (os que a coreografia exercita hoje
  contra SUT real), com os caminhos de autenticação
  registrados por cenário.
- `rodada::contrato` — a suíte de contrato do #5 como
  trilha, função a função; é a trilha do driver falso
  e a porta da injeção de falha nos testes do runner
  (um driver defeituoso sob medida reprova uma função
  no meio e a rodada tem que parar nela, desmontar e
  registrar).

Os testes de aceite dos drivers passam a chamar a
biblioteca e a afirmar o vetor de resultados (incluindo
as guardas, que viram asserções sobre as células de
divergência) — o comportamento medido não muda, muda
onde ele mora. A suíte de contrato continua sendo a
régua dos drivers, sem alteração.

## O que fica de fora, nomeado

- SUT×SUT (Burburinho × Prosody nos dois sentidos) é a
  rodada inaugural do #11 — o runner deste ticket
  entrega as trilhas acima e o formato; a trilha
  `s2s:burburinho×prosody` entra lá.
- Trilhas de XEP e a expansão da matriz (ejabberd,
  Openfire, Sereno, Cochicho) são tickets próprios,
  como colunas novas desta mesma matriz.
- Agendamento de rodadas: fora (decisão posterior, no
  corpo do ticket).

## Estado entregue (ph9 do #10)

O runner e a biblioteca `rodada` estão na main: as
trilhas de contrato, c2s e s2s rodam pelo binário e
pelos testes com o mesmo placar em matriz, e a rodada
real das duas trilhas c2s passa no head (76/76 testes).
A mutação do diff foi avaliada na fatia
`rodada/mod.rs` + `rodada/contrato.rs`; o restante
(binário e roteiros) e os escapados nomeados moram no
ticket #28. A primeira rodada nesta régua é o #11.

## Fechamento da dívida (#28) — desenho

As fatias que faltavam, por linha: o contrato da
rodada ganha dublês de um defeito só sobre o
`DriverFalso` dirigindo `executar_contrato`
(`tests/rodada_contrato_falhas.rs`) — segundo
provisionar que aceita ou erra com o código errado,
duplicar que aceita, prova incompleta, endereços
vivos pós-desmontagem, instantes iguais nos logs,
disco sem domínio com e sem `identity`; o binário
ganha o algoritmo de data como função pura
`de_epoch` com épocas conhecidas e testes de
processo pros caminhos de `main`
(`tests/runner_processo.rs`); e os roteiros c2s/s2s
são avaliados na linha lenta contra
`tests/burburinho.rs`, em shards.

**Resultado (fechamento do #28).** 204 mutantes nas
quatro fatias: 150 pegos, 28 inviáveis, 4 detectados
por não-terminação (verificados à mão) e 22 nomeados
abaixo — nenhum sem explicação.

- `rodada/contrato.rs` — 26: 23 pegos (um deles, o
  `==`→`!=` das capacidades, classificado timeout
  pela ferramenta sob carga e morto à mão), 3
  inviáveis, 0 escapados. Os dublês novos incluem a
  régua de repetição do disco: Timeout repete e
  passa, erro seco não repete, Timeout sempre esgota
  relatando as tentativas.
- `bin/runner.rs` — 94: 88 pegos; 4 de `i += 1`→`-=`
  no laço de argumentos detectados por laço infinito
  (provado à mão: o mutante trava, o original sai 0);
  2 equivalentes provados — o ramo `else` de `era`
  em `de_epoch` é inalcançável pra qualquer entrada
  (segundos são `u64`, logo `z` é sempre positivo).
  As datas discriminantes de `yoe` (1970-03-01 e o
  `doe=0` de 2000-03-01) foram achadas por varredura
  exaustiva do algoritmo.
- `rodada/c2s.rs` — 58: 27 pegos (3 deles à mão, nas
  trilhas dos próprios SUTs: a prioridade `−1` do C7
  no Prosody e no ejabberd, e o `>=` do arquivo no
  ejabberd), 17 inviáveis, 14 nomeados: 10 da guarda
  de repetição do handshake (linhas 408–429 de
  `conectar`/`retomar` — só observável quando o
  handshake TLS falha de verdade, a falha
  intermitente do burburinho#65 que a bancada
  caixa-preta não injeta), 2 de `erro_agente`
  (o texto Debug do erro, prosa de evidência), 1 do
  C8 (`&&`→`||` entre as duas metades da retomada —
  só discrimina se o SUT errar exatamente uma das
  metades, o que a bancada não injeta) e 1 provado
  escapado à mão: a prioridade `−1`→`1` do C7 no
  Openfire não muda a célula, porque a célula dele
  já é a divergência nomeada dos carbons.
- `rodada/s2s.rs` — 26: 12 pegos (os 3 `!=`→`==` do
  caminho EXTERNAL mortos à mão, um por SUT), 8
  inviáveis, 6 nomeados — a mesma guarda de
  repetição do handshake em
  `conectar_alice_burburinho`.

**Armadilha de ambiente medida neste ciclo:** com o
`TMPDIR` da mutação em disco (overlay), o C5 do
Burburinho reprova na linha de base — a entrega
offline não pousa em 5 tentativas (68 s contra 15 s
em tmpfs), porque o diretório da instância
bind-montado no contêiner cai no overlay e o
armazenamento do SUT arrasta. A bancada de mutação
roda com `TMPDIR` em tmpfs dedicado
(`~/mutantes-ram`, 3 GB, montado na sessão; a VM
nova pede a montagem de novo).
