# SPEC-001: Protocolo E2E de XMPP — fundação do instrumento

Instrumento E2E de XMPP da fábrica Tulipa: uma bancada
descartável, multi-servidor, que prova cliente-servidor
(c2s) e servidor-servidor (s2s) de ponta a ponta, nos
moldes do instrumento de federação ActivityPub
(`lumen/e2e_ap_federation`, SPEC-001 dele).

Esta é a especificação permanente do instrumento. Ela
define o contrato que todos os outros tickets deste repo
implementam; divergência entre uma implementação e esta
spec é defeito da implementação, até que a spec seja
emendada por ticket próprio.

Estado: vigente a partir do ticket #2 (2026-12-24).
Linguagem do instrumento: **Rust**. Ciclo de trabalho:
GOST/GOSPLAN via cccp, ticket antes de código, laudo na
fase 9.

## Papéis

- **Sistema sob teste (SUT):** o servidor, cliente ou
  bouncer cujo comportamento a rodada mede. Na onda 1:
  os servidores Prosody, ejabberd, Openfire e
  Burburinho; o cliente Cochicho; o bouncer Sereno.
- **Agente validador (estágio P):** cliente c2s nosso,
  em Rust, que fala o protocolo cru por socket — sem
  biblioteca de cliente por cima — pra que um erro
  medido seja do servidor, não da biblioteca (ticket #3).
- **Peer s2s roteirizado (estágio P):** servidor XMPP de
  bancada nosso, que fala s2s de verdade com roteiro
  configurável de autenticação e certificados (ticket
  #4). É a ponta de referência do s2s: o que ele aceita
  e recusa é decisão escrita, não comportamento herdado
  de uma implementação de terceiros.
- **Driver:** a implementação do contrato de driver
  (seção própria) pra um SUT: provisiona, opera e
  desmonta aquele sistema sem o runner conhecer o
  sistema por dentro.
- **Harness:** o pacote de provisionamento descartável
  de um SUT (imagem pinada ou processo isolado, config
  gerada, contas, certificados), mora em `servidores/`
  (servidores e bouncer) e `clientes/` (clientes).
- **Runner:** o comando único que sobe a matriz pedida,
  roda a coreografia, para no primeiro vermelho, desmonta
  tudo e gera o pacote de auditoria da rodada
  (ticket #10).

## Dois estágios: P valida protocolo, R caça idiossincrasia

### Estágio P — protocolo

O SUT conversa com as nossas pontas de referência
(agente validador no c2s, peer roteirizado no s2s).
O estágio P prova **conformidade com a coreografia**:
cada passo numerado ou passa como a spec manda, ou a
divergência é do SUT — as nossas pontas não têm
comportamento não-escrito pra culpar.

O estágio P **não** prova interoperabilidade com
nenhuma implementação real em particular.

### Estágio R — implementações reais

Dois SUTs reais conversam entre si (c2s de um cliente
real contra um servidor real; s2s entre dois servidores
de bases distintas), dirigidos pelos drivers e medidos
pelo agente validador como observador quando couber.
O estágio R caça **idiossincrasia**: o que cada
implementação faz diferente da outra e da spec —
dialeto de dialback, EKU de certificado, ordem de
features, formato de erro.

O estágio R **não** redefine a coreografia: divergência
entre dois reais se mede contra o placar do estágio P,
e o que falhar vira achado nomeado (ticket novo), nunca
ajuste silencioso da régua.

Uma rodada completa declara, por item da coreografia,
em qual estágio ele foi provado.

## Princípio descartável

Todo SUT sobe **do zero** pela bancada e é **desmontado
no fim** da rodada, com a desmontagem provada no pacote
de auditoria (processo morto, contêiner removido, portas
livres, diretório temporário apagado):

- provisionamento por contêiner OCI com imagem pinada
  por versão **e** digest, ou, onde contêiner não estiver
  disponível no ambiente de execução, processo local
  isolado em diretório temporário próprio — a escolha é
  do harness e fica registrada na rodada; o contrato de
  driver não muda com ela;
- configuração gerada pela bancada a partir de modelos
  versionados neste repo, nunca copiada de um servidor
  em produção;
- rede selada: os SUTs só falam entre si e com as pontas
  da bancada (loopback ou rede de contêineres interna);
  nenhum pacote da rodada sai pra rede pública;
- domínios internos sob o TLD `.test` (RFC 2606),
  resolvidos pelo DNS da bancada ou por resolução
  interna equivalente: `alfa.test` e `beta.test` são os
  dois domínios canônicos da coreografia (um por SUT
  quando há dois lados), com subdomínios de componentes
  quando o passo pede (`conference.alfa.test` etc.);
- contas criadas pela bancada na hora, com senhas de
  bancada geradas por rodada e descartadas com ela —
  nenhuma credencial real, de nenhuma pessoa, em nenhum
  passo.

### Certificados e a CA de bancada

A âncora de confiança da bancada é uma **CA local
gerada por rodada** (rcgen), raiz dos certificados dos
dois lados. Cada SUT recebe certificado do seu domínio
emitido por essa CA, salvo quando o cenário pede outra
coisa — e os cenários nomeados são:

- **certificado estilo Let's Encrypt:** folha válida na
  CA de bancada, com EKU **somente `serverAuth`**, sem
  `clientAuth`. É o certificado que os servidores reais
  apresentam no mundo; é a regressão permanente do
  defeito do Burburinho (burburinho#50: EXTERNAL exigia
  EKU clientAuth do par e o dialback não apresentava
  certificado). Toda rodada s2s roda ao menos um par com
  esta variante;
- **certificado autoassinado / fora da CA:** o par sem
  certificado confiável. O comportamento esperado é o
  fato medido na bancada A do Burburinho e escrito na
  coreografia s2s (passo S5): com `s2s_secure_auth`, a
  conexão é recusada na abertura, nos dois sentidos, e
  o dialback não entra em cena.

## Proibição de sparring

Nenhum servidor de produção, domínio público ou conta
real é ponta de teste deste instrumento. Em particular:

- o ATOM (Prosody de produção da Lumen) **não** é
  tocado, consultado nem usado como referência viva por
  nenhuma rodada — a bancada B do aceite do Burburinho
  (burburinho#33) é frente separada, via tulipa-infra,
  com aval nomeado dela, e não entra neste instrumento;
- nenhum registro DNS público é criado ou alterado por
  uma rodada;
- configuração de produção não é copiada pra bancada: os
  modelos de config dos harnesses são escritos a partir
  da documentação pública de cada implementação.

Servidor real não é ambiente de teste.

## Contrato de driver

Todo SUT entra na bancada por um driver que implementa
**a mesma interface**. O runner só conhece o contrato;
o harness é problema do driver.

### Forma

- O driver é uma biblioteca Rust deste repo, invocada
  pelo runner em processo — sem shell entre o runner e
  o driver, sem estado fora do diretório da rodada.
- Toda operação é síncrona do ponto de vista do runner,
  com espera por condição (polling com prazo), nunca
  `sleep` fixo como sincronização.
- Toda falha é um **erro nomeado** do contrato (lista
  abaixo), com a evidência (trecho de log, stanza,
  código de saída) anexada — nunca um `bool` calado.

### Operações

1. `provisionar` — sobe o SUT do zero no domínio e com
   o cenário de certificado pedidos, no diretório da
   rodada; devolve o handle da instância. Erro se
   qualquer porta esperada não abrir no prazo.
2. `criar_conta` — cria uma conta no SUT pela via
   nativa dele (CLI, API ou stanza de registro, conforme
   o harness declara), com a senha de bancada dada.
3. `anotar_enderecos` — devolve os endereços c2s e s2s
   da instância (host, portas STARTTLS e Direct TLS)
   como a bancada os alcança na rede selada.
4. `ler_disco` — lê, por um cliente da bancada, o
   `disco#info` e o `disco#items` que o SUT anuncia, e
   devolve o anúncio cru (XML) pra conferência.
5. `coletar_logs` — devolve os logs do SUT desde o
   `provisionar`, marcados por instante, pro pacote de
   auditoria.
6. `desmontar` — para o SUT, remove contêiner/processo,
   apaga o diretório da instância e **prova** a
   desmontagem (portas livres, processo ausente); a
   prova entra no pacote de auditoria.

Capacidades declaradas: cada driver declara, num
manifesto lido pelo runner, o que o seu SUT suporta da
coreografia (ex.: MAM, carbons, dialback, WebSocket),
pra rodada não cobrar de um SUT o que ele não anuncia —
item não suportado é **declarado**, nunca reprovado em
silêncio nem marcado como pulado sem registro.

### Erros nomeados

`ERR_PROVISIONAMENTO`, `ERR_PORTA_NAO_ABRIU`,
`ERR_CONTA`, `ERR_ENDERECO`, `ERR_DISCO`,
`ERR_LOG_INDISPONIVEL`, `ERR_DESMONTAGEM`,
`ERR_CAPACIDADE_NAO_DECLARADA`. Erro fora desta lista é
defeito do driver, a corrigir no ticket dele.

### Suíte de contrato e driver falso

O contrato é provado por uma **suíte de contrato**
(ticket #5): o mesmo conjunto de testes roda contra o
driver falso (implementação de referência em memória,
que simula um SUT mínimo) e contra cada driver real.
Driver novo só entra na matriz quando a suíte de
contrato passa inteira contra ele. O driver falso é
também a ponta com que o runner é testado sem servidor
nenhum.

### Régua de repetição registrada (contenção)

A bancada divide a máquina com o resto da fábrica, e
passos com prazo fixo reprovam sob contenção sem o SUT
dever nada (família medida nos tickets #21 e #35: a
entrega offline do C5 e a consulta de disco da suíte de
contrato estourando o prazo em janelas de carga alta,
com o mesmo caminho medindo rápido em janela quieta).
Pra esses passos vale a régua que nasceu no C1 contra a
corrida do burburinho#65, generalizada pelo #35:

- **Teto de 5 tentativas**, o mesmo do C1 e da retomada
  do C8.
- **Repete só a falha de prazo nomeada** — no agente,
  `ERR_TIMEOUT_PASSO`; na consulta de disco, o erro de
  leitura `Timeout`. Qualquer outra falha encerra o
  passo na hora, com a evidência original.
- **A asserção não afrouxa**: cada tentativa executa o
  passo inteiro e cobra o mesmo fato. No C5, o corpo da
  mensagem muda por tentativa (a primeira usa o corpo
  canônico; as seguintes levam o sufixo da tentativa),
  pra entrega de uma tentativa anterior não satisfazer a
  espera da seguinte — o que passa é sempre a entrega
  da mensagem **desta** tentativa, mandada com o Bob
  fora e recebida na volta dele.
- **Tentativas à mostra**: a evidência da célula
  registra em que tentativa o passo passou; no
  esgotamento, a falha sai com o número de tentativas e
  o último erro — falha de verdade continua falha,
  nunca vira passa silencioso nem some do placar.
- O assentamento de 500 ms do C5 segue dentro de cada
  tentativa: a sincronização pela presença
  `unavailable` mediu pior no Burburinho (a entrega
  passou a falhar sempre) e não substitui o prazo.

Aplicações: o handshake do C1 e a retomada do C8
(originais da régua), o passo C5 das duas trilhas c2s
(Prosody e Burburinho, que dividem o mesmo desenho de
prazo fixo) e a consulta de disco da suíte de contrato
(leitura idempotente, repetida inteira a cada
tentativa).

## A coreografia

Uma coreografia numerada só, com duas metades: c2s
(C) e s2s (S). Cada passo tem pré-condição, ação e
**asserção** — o que tem que ser verdade no fio, não só
"não deu erro". Numa rodada, cada passo executado ganha
uma linha no placar: passou, falhou (com a evidência)
ou não se aplica (capacidade não declarada pelo SUT).

### Coreografia c2s (C)

Pré-condição: SUT provisionado no domínio `alfa.test`,
contas `alice@alfa.test` e `bob@alfa.test` criadas pela
bancada. O ator é o agente validador, salvo quando a
rodada declara um cliente real como ator (estágio R).

- **C1 — Login STARTTLS.** Stream em claro, `<starttls/>`,
  `<proceed/>`, subida TLS com SNI do domínio, stream de
  novo, SASL SCRAM-SHA-256, bind de recurso. Asserção:
  sessão aberta, JID completo devolvido pelo bind,
  certificado apresentado é o do domínio, emitido pela
  CA de bancada.
- **C2 — Login Direct TLS.** O mesmo, pela porta de TLS
  direto, com o mesmo certificado por SNI.
- **C3 — Roster e presença.** Alice adiciona Bob,
  subscribe, Bob aceita e assina de volta, os dois lados
  em `both`; presença anunciada por um é vista pelo
  outro; presença **não** vaza pra quem não assina.
- **C4 — Mensagem ida e volta.** `type='chat'` com corpo
  nos dois sentidos, entregue ao vivo, `from` reescrito
  pro JID completo real de quem mandou.
- **C5 — Offline.** Bob sai (com `unavailable` visto por
  Alice), Alice manda; Bob volta e recebe **uma vez
  só**, da fila offline.
- **C6 — Arquivo (MAM).** Um segundo recurso de Alice
  consulta o arquivo da conversa com Bob: os `<result>`
  trazem as mensagens de C4 e C5 em `<forwarded>` com
  `<delay>`, e o `<fin>` fecha com a contagem certa.
- **C7 — Carbons.** Com carbons ligados no segundo
  recurso, ele recebe a cópia `<received>` da mensagem
  que Bob manda pro recurso principal de Alice, e a
  cópia `<sent>` da que Alice manda.
- **C8 — Queda e retomada (XEP-0198).** O recurso
  principal ativa stream management, confirma a primeira
  de duas mensagens, **não** confirma a segunda e cai
  sem adeus; na reconexão, `<resume/>` com o `previd`
  certo devolve `<resumed/>` e reenvia **só** a não
  confirmada, sem duplicar a confirmada.

### Coreografia s2s (S)

Pré-condição: dois lados provisionados, `alfa.test` e
`beta.test`, um SUT (ou o peer roteirizado) de cada
lado, federação ligada nos dois, contas
`alice@alfa.test` e `carol@beta.test`. Os passos rodam
**nos dois sentidos** (alfa→beta e beta→alfa) salvo
menção contrária.

- **S1 — Descoberta.** A consulta diagnóstica de um
  lado lê o `disco#info` e o `disco#items` do outro
  pela via s2s: identidade, capacidades e componentes
  conferidos contra o que o harness do outro lado
  declara. Divergência entre o config e o fio é achado.
- **S2 — EXTERNAL + mensagem ida e volta.** Com
  certificados válidos na CA de bancada, a via estabelece
  por SASL EXTERNAL; mensagem de Alice pra Carol é lida
  na outra ponta com o `from` certo, e a resposta volta.
  O caminho de autenticação usado fica registrado sem
  maquiagem: se cair pra dialback, escreve-se dialback.
- **S3 — Presença cruzada.** Subscribe, aceite e
  presença de entrada e saída cruzando a fronteira, sem
  vazamento antes do aceite.
- **S4 — EXTERNAL com certificado estilo Let's
  Encrypt.** O mesmo que S2, mas o par apresenta a
  variante só-`serverAuth`. Asserção: a via estabelece
  por EXTERNAL — aceitar o certificado real de servidor
  é o comportamento certo; exigir `clientAuth` é o
  defeito do burburinho#50 e reprova o passo.
- **S5 — O par sem certificado confiável.** Um terceiro
  domínio com certificado autoassinado tenta federar
  com um SUT com `s2s_secure_auth` ligado. Asserção (o
  fato medido): recusa na abertura do stream, nos dois
  sentidos, erro devolvido ao remetente, nenhuma
  mensagem cruza, nenhum dialback é tentado pelo lado
  que exige autenticação segura.
- **S6 — Dialback onde ele é a reserva.** Com um lado
  configurado sem `s2s_secure_auth` (cenário declarado
  no harness), o par sem certificado válido federa por
  dialback XEP-0220, com o verificador apresentando o
  certificado do domínio local. Asserção: a via
  estabelece por dialback e a mensagem cruza; o caminho
  fica registrado como dialback.
- **S7 — Erros de federação.** Mensagem pra domínio
  inexistente na bancada devolve `remote-server-not-found`;
  pra domínio provisionado e depois desmontado,
  `remote-server-timeout` (ou o erro nomeado que a
  implementação declara); stanza com remetente forjado
  de um terceiro domínio é descartada e não entregue.

## Matriz da onda 1

| SUT | Papel | Ticket |
|-----|-------|--------|
| Prosody | servidor de referência | #6 |
| Burburinho | servidor, primeiro SUT | #9 |
| ejabberd | servidor, expansão | #7 |
| Openfire | servidor, expansão | #8 |
| Cochicho | cliente c2s | #12 |
| Sereno | bouncer entre cliente e servidor | #13 |

Rodadas nomeadas da onda 1: a **rodada inaugural**
(#11) — c2s no Burburinho e no Prosody, s2s Burburinho
× Prosody; e a **rodada Sereno/Cochicho** (#14) —
Cochicho × Sereno × Prosody descartável e Cochicho
direto × Burburinho descartável.

Versões dos SUTs de terceiros são pinadas nos harnesses
(versão e digest registrados no manifesto do driver);
atualização de versão de um SUT é ticket próprio, com
rodada de regressão contra o placar anterior.

## Pacote de auditoria por rodada

Toda rodada — verde ou vermelha — gera um pacote em
`docs/sessions/<data>-<id>/` contendo:

- `placar.md` — a tabela da coreografia: por passo,
  estágio (P/R), SUT(s), resultado e, na falha, o
  ponteiro pra evidência;
- `transcript.md` — a narrativa da rodada: matriz
  pedida, versões e digests dos SUTs, cenário de
  certificado de cada par, decisões tomadas durante a
  execução;
- `artifacts/` — logs dos lados envolvidos, anúncios
  disco crus lidos, e a prova de desmontagem de cada
  instância.

Rodada sem pacote não aconteceu. O placar é a régua
das rodadas seguintes e das migrações pós-entrega.

O modelo de trilhas e a matriz consolidada que resume
esses pacotes sem reescrevê-los estão no
[ADENDO-001](ADENDO-001-trilhas-e-matriz.md), parte
permanente desta spec a partir do ticket #22.

## Ordem de execução

A ordem dos tickets deste instrumento é a registrada
no comentário 25247 do ticket #2, por tranches:
fundação (esta spec, contrato de driver, agente
validador, peer s2s), primeiros servidores (Prosody,
Burburinho), fecho do núcleo (runner, rodada
inaugural), expansão da matriz (ejabberd, Openfire) e
clientes/bouncer próprios (Cochicho, Sereno, rodada
deles). Número de ticket é identidade, não ordem.

## Pós-entrega: migração dos roteiros do Burburinho

Decisão registrada no comentário 25228 do ticket #2:
entregue este instrumento, os roteiros de aceite
versionados do Burburinho (`docs/aceite-v1.md`,
`docs/aceite-federacao.md` e os que nascerem) migram
pra cá como cenários desta suíte, contra servidor
descartável, um ticket por roteiro criado na época,
com o placar antigo como régua — o que passava lá tem
que passar aqui, item a item; divergência vira achado
nomeado. A suíte interna do Burburinho não migra
(caixa-branca, parte do ciclo GOST dele; este
instrumento é caixa-preta) e a camada ao vivo contra o
ATOM não migra (frente separada, via tulipa-infra).

## Decisões recusadas

- **Sparring contra servidor real** (o ATOM ou qualquer
  produção) como bancada de rotina: contamina conta,
  roster, arquivo e estado de um serviço no ar, e a
  rodada não é repetível. Recusado; o descartável
  configurado do zero prova o mesmo protocolo sem o
  custo.
- **Um instrumento por SUT** (uma bancada dentro de cada
  repo): duplicaria agente, coreografia e régua, e a
  comparação entre implementações — a razão do
  instrumento existir — se perderia. Um instrumento,
  vários drivers.
- **Biblioteca de cliente XMPP pronta no agente
  validador:** o erro de uma biblioteca viraria
  indistinguível do erro do SUT. O agente fala o
  protocolo cru; bibliotecas são bem-vindas nos SUTs e
  nos clientes sob teste, que é onde elas são o objeto.
- **Certificado "completo" (com clientAuth) como único
  cenário s2s:** foi assim que o defeito do
  burburinho#50 escapou da bancada de laboratório. A
  variante estilo Let's Encrypt é cenário permanente
  (passo S4), não exceção.

## Fora de escopo desta SPEC

- Implementar qualquer peça — agente, peer, drivers,
  harnesses e runner têm tickets próprios (#3–#10).
- XEPs fora da coreografia (ex.: MUC, pubsub/PEP,
  upload HTTP): entram por emenda desta spec, com
  passos numerados novos, quando um SUT ou uma frente
  pedir.
- A camada ao vivo contra o ATOM (bancada B do
  burburinho#33) e qualquer prova que precise de rede
  pública, DNS público ou conta real.
- Clientes gráficos de terceiros como atores: a
  coreografia é por socket, falando o protocolo; o que
  um cliente gráfico faz nestes passos passa pelas
  mesmas stanzas.

## Aceite do #2

Esta spec cobre, um a um, os itens do escopo do ticket
#2: os dois estágios e o que cada um prova e não prova;
o contrato de driver com operações, capacidades e
erros nomeados, mais a suíte de contrato e o driver
falso; a coreografia numerada c2s (C1–C8) e s2s
(S1–S7); o princípio descartável com CA de bancada e a
variante estilo Let's Encrypt; a proibição de
sparring; o pacote de auditoria por rodada; a matriz
da onda 1 com Cochicho e Sereno; e a linguagem do
instrumento (Rust). O README aponta pra esta spec como
o desenho vigente.
