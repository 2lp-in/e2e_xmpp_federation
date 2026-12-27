# O harness descartável do Burburinho (ticket #9)

O primeiro sistema sob teste de verdade do instrumento:
o Burburinho (servidor XMPP em Rust da fábrica, repo
`lumen/burburinho`) julgado por fora, pela bancada
externa — não pelas bancadas internas dele. Os roteiros
permanentes dele (`docs/aceite-v1.md` e
`docs/aceite-federacao.md` no repo dele) são a referência
do que a coreografia cobra; nada deles é copiado pra cá:
quem prova é o agente validador (#3) e o peer roteirizado
(#4), pelas portas públicas do servidor.

## O artefato: um commit, não um pacote

Diferente do Prosody (pacote pinado do sistema), o
artefato aqui é o **código-fonte num commit
identificado**:

- a fonte é localizada por `E2E_BURBURINHO_SRC` ou pelo
  clone irmão `../burburinho` (o layout da fábrica: os
  dois clones lado a lado em `~/workspace/gambi/`);
- o commit sob teste é **pinado no driver**
  (`COMMIT_PINADO`), como a SPEC-001 manda pra versão
  de SUT — nada de ler o `HEAD` da fonte a cada
  provisionamento: a fonte é frente viva e o alvo
  andava no meio da rodada (medido na execução deste
  ticket: um commit novo da frente dele pousou durante
  a suíte e disparou uma construção fria de minutos,
  com cada teste arriscando um artefato diferente).
  O pino só anda por ticket de atualização de versão;
  `E2E_BURBURINHO_COMMIT` sobrepõe o pino pra essas
  rodadas. O commit fica registrado no driver
  (`commit_sob_teste()`), junto do hash SHA-256 do
  binário construído;
- a construção acontece **fora** da árvore da fonte:
  `git clone --local` pra um cache da bancada
  (`~/.cache/e2e-xmpp-federation/burburinho/<commit>/`),
  checkout do commit exato e `cargo build` com
  `CARGO_TARGET_DIR` no cache. Clone local só transporta
  objetos commitados — a árvore de trabalho da fonte,
  que é frente viva de outro ciclo, nunca é tocada nem
  contamina o artefato; rebuild do mesmo commit é
  reaproveitado do cache.

## A instância

Um contêiner `burburinho serve` por provisionamento
(ticket #39), da imagem que a bancada constrói do
binário do commit (`docs/conteineres.md`), com
diretório próprio sob o temporário do sistema, montado
no contêiner no mesmo caminho:

- config TOML gerada pela bancada: `data_dir` da
  instância, as quatro portas sorteadas (c2s STARTTLS e
  Direct TLS, s2s STARTTLS e Direct TLS) e um `[[vhost]]`
  com o domínio do pedido, certificado e chave da CA da
  bancada e `federation = true`;
- contas pela via nativa dele: um contêiner descartável
  da mesma imagem roda `burburinho --config <cfg> user
  add <jid>`, senha pela primeira linha do stdin, como
  a CLI dele manda;
- logs são o stdout/stderr do servidor, guardados pelo
  runtime (`podman logs`) e sincronizados pro arquivo
  da instância na coleta e na desmontagem (o
  `coletar_logs` numera as linhas como instante, o
  mesmo contrato do Prosody);
- disco lido pela conta de serviço com o maquinário do
  agente (SCRAM-SHA-256 + `disco#info`/`disco#items`),
  pela porta de **Direct TLS** — a consulta pós-TLS é a
  mesma do driver do Prosody, compartilhada entre os
  dois drivers; a via de subida é que muda, pelo
  defeito abaixo.

## O defeito que a bancada mediu nele (burburinho#65)

A subida STARTTLS da porta 5222 tem uma corrida: o
laço de aceite arma o teto de leitura de 100 ms
(`SESSION_POLL`) no soquete **antes** da negociação, e
o `complete_io` do handshake herda o teto — sob
qualquer soluço de escalonamento maior que 100 ms
entre os voos do handshake, uma leitura devolve EAGAIN
e a conexão morre (o cliente vê EOF). Medido nesta
bancada sob carga: 1 em 8 logins STARTTLS mortos, com
`ERR_TLS: handshake: Resource temporarily unavailable`
no log dele; Direct TLS (5223) 3/3 limpos, e as outras
portas (5269/5270) têm a postura certa — o teto só
entra depois do handshake. O defeito é dele e está
ticketado no repo dele (**burburinho#65**); a bancada
não conserta SUT. O que ela faz:

- o disco (leitura de bancada) sobe pela porta de
  Direct TLS, cuja postura é a correta — medir o
  defeito de novo a cada consulta não acrescenta nada;
- o passo C1 da rodada c2s mede a subida STARTTLS como
  ela é: tenta de novo **só** quando a falha é essa
  (EOF de handshake), e o número de tentativas de cada
  login vai pro placar, sem maquiagem. Qualquer outra
  falha de conexão é dura.

## Os dois problemas de borda — e as respostas da bancada

O Burburinho foi escrito pra produção, não pra bancada:
a loja de confiança dele é a **do sistema operacional**
(`rustls-native-certs`, carregada na subida, sem knob de
config) e a resolução s2s dele é **DNS de verdade**
(SRV por UDP pros nameservers do `/etc/resolv.conf`;
A/AAAA por `getaddrinfo`). Sem mexer em nenhuma linha
dele — SUT não se adapta à bancada, a bancada é que
encena o mundo — o harness responde nas bordas do
sistema operacional:

1. **Confiança:** o contêiner sobe com
   `SSL_CERT_FILE=<ca-da-bancada.pem>` no ambiente. É a
   variável que o carregador de raízes do sistema
   (`openssl-probe`, sob o `rustls-native-certs`) honra
   pra localizar a loja. Se um dia ele não honrar, a
   rodada EXTERNAL reprova e o fato vira ticket no repo
   dele — a bancada não finge que injetou âncora.
2. **Resolução:** o contêiner sobe com o
   `/etc/resolv.conf` de bancada montado sobre o dele,
   só pra ele: nameserver `127.0.0.1`, um
   respondedor DNS mínimo do próprio driver (UDP :53,
   thread da instância) que responde SRV dos domínios
   da coreografia a partir de uma tabela que a rodada
   registra (`registrar_srv`), A dos nomes conhecidos
   pra 127.0.0.1 e NXDOMAIN pro resto — é o "DNS da
   bancada" que a SPEC-001 pede, e é por ele que
   tanto o SRV dele quanto o `getaddrinfo` (que
   consulta o mesmo resolv.conf) resolvem.
   O contêiner morre com a instância; nenhum arquivo do
   sistema é alterado, nenhuma outra frente da máquina
   enxerga a bancada. A rede continua selada: o SUT só
   alcança o loopback e as pontas da bancada.

   O fato de ambiente que este desenho respeita —
   medido pela bancada de federação do próprio
   Burburinho e reconferido aqui: nesta VM o envio UDP
   por soquete **não conectado** é barrado (EPERM no
   `sendto`), mas o envio por soquete UDP **conectado**
   passa. O resolvedor dele já consulta por soquete
   conectado; o respondedor da bancada devolve cada
   resposta por um soquete conectado ao cliente,
   amarrado na mesma porta 53 com `SO_REUSEADDR` —
   sem isso, nenhuma resposta voltaria.

E o caminho de volta do dialback: quando o SUT origina
dialback pro peer, o peer (como recebedor) verifica a
chave conectando no servidor autoritativo do domínio
remetente — que é o próprio SUT. Pra isso a mini-DNS da
`Rede` aprende a registrar um servidor real
(`Rede::registrar_servidor`), com os endereços que o
driver anuncia; até aqui ela só conhecia peers.

## Manifesto declarado

O que o Burburinho anuncia e a bancada cobra dele:
`mam`, `carbons`, `stream_management` e `dialback`
verdadeiros, `direct_tls` verdadeiro (ele serve as duas
portas diretas, c2s e s2s), `websocket` falso. Item não
declarado a rodada não cobra; divergência entre o
manifesto e o fio é achado.

## Divergências nomeadas, com guarda

Além do defeito do #65 (medido, contornado sem
maquiagem), a rodada mediu duas divergências do SUT
contra a régua da SPEC-001. As duas estão ticketadas
no repo dele e entram nos testes como **divergência
nomeada com guarda**: o teste afirma o comportamento
divergente exato e reprova se ele mudar em qualquer
direção — quando o SUT corrigir, a guarda quebra de
propósito e o passo volta à forma da SPEC no mesmo
movimento em que a guarda sai. Verde por maquiagem,
não: o placar imprime as duas, nomeadas.

- **burburinho#67 — disco sem `from`.** O resultado de
  `disco#info`/`disco#items` pro próprio domínio sai
  sem o atributo `from` (RFC 6120 §8.1.2.1), então o
  anúncio cru não contém o domínio provisionado e o
  item `disco` da suíte de contrato reprova só por
  isso. A guarda confere que é o **único** item
  reprovado e que a evidência tem a forma exata da
  divergência (resposta com identidade, sem o domínio).
- **burburinho#68 — C7-chegada (corrigido na origem
  em 2026-12-26).** No caminho de JID bare, o
  Burburinho entregava o original a **todas** as
  sessões ao vivo, inclusive a de prioridade −1, e
  não gerava a cópia `received` — divergência da RFC
  6121 §8.5.2.1.1 e da coreografia C7 da SPEC-001 (a
  cópia `sent` sempre funcionou). A correção pousou
  no repo dele (PR #87, merge `3d34b61`), com a
  sucessão da régua escrita no `docs/carbons.md`
  dele. Desde o ticket #37 deste instrumento, a
  guarda do C7 **mede a forma que chegar**: original
  no recurso principal + `received` no de prioridade
  −1 é `passa`; a forma antiga, se reaparecer, volta
  a ser nomeada como divergência `burburinho#68` —
  a célula muda pela medição, não por decreto, e o
  histórico da matriz guarda a divergência original.
  **Remedido em 2026-12-26** (pacote
  `docs/sessions/2026-12-26-remedicao-c7/`, SUT no
  commit `3d34b61`): a forma corrigida medida —
  original no recurso principal, `received` no
  tablet, `sent` ok — e a célula virou `passa` na
  visão atual da matriz.

## As rodadas do aceite (tests/burburinho.rs)

- A suíte de contrato inteira contra o driver.
- Rodada c2s: o agente validador roda a coreografia
  C1–C8 contra o Burburinho descartável (SCRAM-SHA-256,
  roster/presença sem vazamento, ida e volta, offline,
  MAM, carbons, queda e retomada SM).
- Rodada s2s: o peer roteirizado federa com o
  Burburinho nos dois sentidos — S2 por EXTERNAL com
  certificado completo, S4 por EXTERNAL com a folha
  estilo Let's Encrypt do peer (só `serverAuth`: é a
  regressão do burburinho#50 medida no servidor
  corrigido), S1 com o disco lido pela via s2s, e a
  perna de dialback com o peer de certificado não
  confiável, onde o caminho que o SUT aceitar (ou a
  recusa dele) fica registrado sem maquiagem.

Defeito do SUT que a rodada achar vira ticket nomeado
no repo `lumen/burburinho` — nunca conserto dentro
deste ticket; defeito da bancada se corrige aqui.

## Estado entregue

Suíte completa verde (67/67): contrato com a guarda
do #67, rodada c2s C1–C8 com a guarda do #68 no
C7-chegada (a guarda virou medição de forma no #37,
com a célula remedida pra `passa` contra a main
pós-correção — ver a entrada do #68 acima),
C7-chegada e o placar de tentativas do C1 à mostra
(a corrida do #65 apareceu uma vez nesta execução:
alice com 2 tentativas), rodada s2s nos três
caminhos (EXTERNAL completo, EXTERNAL estilo Let's
Encrypt, dialback). O commit sob teste fica
registrado a cada rodada pelo driver.

## Mutação do diff (fase 7)

O diff deste ticket tem 127 mutantes. A fatia de
`src/peer/mod.rs` + `src/prosody.rs` (16) foi avaliada:
5 pegos, 6 inviáveis e 5 escapados nomeados no laudo —
`Rede::registrar_servidor` (fiação que nenhum teste
exercita hoje), os dois `&&` do predicado da consulta
de disco do peer (observáveis só com um injetor de
iq-isca, que a bancada não tem) e as duas aritméticas
de prazo da mesma consulta (não observáveis com
respostas locais rápidas). A fatia de
`src/burburinho.rs` (111) ficou **não avaliada**: o
baseline da árvore copiada do cargo-mutants reprova
sob a carga alta sustentada das frentes paralelas
(load 16–24) nos prazos do C5 e da leitura de disco,
medido duas vezes — a suíte é verde na árvore real
com a máquina quieta. A dívida está registrada no
ticket #25, com o critério de aceite dela.

### Fechamento da dívida (#25) — desenho

O arquivo foi reescrito pelo #39 (driver
conteinerizado): a dívida segue o código atual, que
tem 71 mutantes. O fechamento avalia as duas
linhas: a rápida, com testes de unidade no próprio
arquivo pras funções puras e pro estado não
provisionado do driver (incluindo a extração do
sorteio das quatro portas de `subir_instancia` pra
`sortear_portas()`, sem mudar comportamento), e a
lenta, com a mesma lista avaliada contra a rodada
real de `tests/burburinho.rs`. O que escapar das
duas fica nomeado no laudo do #25, um a um.

### Fechamento da dívida (#25) — resultado

Medido em 2026-12-27: 73 mutantes do arquivo
atual — **57 pegos** (2 deles por timeout: o
sorteio de portas com porta fixa 0/1, laço
infinito), **11 inviáveis** e **5 escapados
nomeados**: a guarda de sucesso do build em
`preparar_artefato` (inalcançável com o cache do
artefato quente — só dispara em cache frio com
build falhando); o `<`→`<=` de `sortear_portas`
(sorteia uma quinta porta e devolve quatro: o
contrato observável não muda); o `&&`→`||` da
repetição por trava de `criar_conta_cli` (só
observável com o `user add` recusando por lock,
que as rodadas não produzem de forma
determinística); e o par do prazo de espera das
portas em `subir_instancia` (`+`→`-` e `>`→`>=`):
o laço testa a conexão antes do prazo, e as
portas abrem nas primeiras sondas em toda rodada
medida — o prazo só decide no caminho de falha.
A suíte completa passou inteira na mesma janela.
