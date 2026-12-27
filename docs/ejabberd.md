# O harness descartável do ejabberd (ticket #7)

O segundo servidor real do estágio R, de base de código
distinta (Erlang): o ejabberd entra na matriz como
harness da própria bancada — contêiner descartável,
configurado do zero a cada provisionamento, direto no
molde conteinerizado do ticket #39 (ver
`docs/conteineres.md`). Nenhum ejabberd fora da bancada
é tocado.

## O artefato pinado

- ejabberd **23.10-1** (pacote Ubuntu 24.04, o candidato
  do apt nesta VM — a mesma procedência do Prosody
  pinado) como **imagem de contêiner** no storage local
  do runtime da bancada:
  `localhost/e2e-ejabberd:23.10-1`. Nada é puxado de
  registro nenhum e nada é instalado no sistema: a
  imagem nasce aqui, da closure de `.deb` do pacote
  pinado e das dependências dele, com a closure de
  bibliotecas pelo `ldd` — a receita das imagens da
  bancada em `scripts/construir-imagens-bancada.sh`,
  que ganha a seção do ejabberd neste ticket.
- O rótulo `org.e2e.versao-pacote` da imagem é gravado
  dos metadados do próprio `.deb` na construção, e o
  driver o confere no provisionar, recusando versão
  diferente com `ERR_PROVISIONAMENTO` — o fail fast
  dos drivers irmãos, mudando só onde o marcador mora.
- Por que o pacote da distribuição e não o tarball ou a
  imagem oficial do projeto: a bancada é hermética por
  desenho (#39) — toda imagem nasce na casa da closure
  pinada, com a versão conferida por rótulo. Trocar a
  procedência por um SUT só quebraria a regra que faz
  a rodada ser reproduzível.

## A instância

- Um contêiner por provisionamento, com o diretório da
  instância montado no contêiner **no mesmo caminho
  absoluto** que tem no host — a configuração gerada
  vale byte a byte dentro dele, como nos irmãos.
- O ejabberd roda em primeiro plano como processo
  principal do contêiner (`ejabberdctl foreground`).
- A configuração `ejabberd.yml` é gerada por instância
  no diretório dela:
  - `hosts`: o domínio da rodada (sempre sob `.test`);
  - listeners em portas sorteadas pela bancada: c2s
    com STARTTLS, c2s em TLS direto e s2s, todos com o
    certificado folha da CA da bancada;
  - `s2s_use_starttls: required` e a CA da bancada
    como âncora de confiança s2s;
  - módulos da coreografia: `mod_roster`, `mod_disco`,
    `mod_mam` (com `default: always` — sem ele o
    23.10 não arquiva a conversa de quem não ligou a
    preferência, e a C6 mede o arquivo do servidor),
    `mod_offline`, `mod_ping`, `mod_carboncopy`
    (os carbons, com o nome histórico do módulo —
    `mod_carbons` não existe: a subida recusa com
    "unknown ejabberd module", e sem o carboncopy o
    iq de ligar carbons volta service-unavailable) e
    `mod_stream_mgmt` (o stream management — sem
    ele a feature nem é anunciada depois do bind e
    o `<enable>` fica sem resposta);
  - log em arquivo no diretório da instância — os
    logs do driver leem dele, com o instante como a
    ordem da linha, como nos irmãos.
- Os dados da instância (mnesia) moram na camada do
  contêiner: nascem e morrem com ele. A prova de
  desmontagem cobra os três fatos de sempre —
  contêiner ausente conferido pelo runtime, portas
  livres, diretório da instância removido — e os logs
  sobrevivem em memória pro pacote de auditoria.

## Fatos medidos na implementação

- **Nome de nó único por instância.** O nome padrão do
  nó Erlang (`ejabberd@localhost`) é recurso único na
  rede host da bancada (o epmd é um só): duas
  instâncias com o mesmo nome se recusam mutuamente
  na subida. O driver nomeia o nó por instância
  (`ERLANG_NODE_ARG=<instância>@localhost`), o mesmo
  nome dos dois lados — instância e contêineres
  irmãos do `ejabberdctl`.
- **A janela de validade dos certificados importa.**
  O padrão do rcgen (1975–4096) mata o `pkix` do
  ejabberd: ele agenda o aviso de expiração com um
  timer proporcional ao prazo (~2070 anos estouram o
  `start_timer` do Erlang), o processo morre e
  nenhum certificado carrega — todo listener TLS
  vira `no_certfile`. A CA da bancada passou a emitir
  com janela 2020–2035 (`src/peer/cert.rs`), curta o
  bastante pro timer e folgada pra bancada; medido
  com folha de 9 anos, o pkix sobe limpo e o
  handshake STARTTLS fecha.
- **Sem `pgrep` o `ejabberdctl` reclama** (ele sonda
  o nó com pgrep): o procps mínimo (`pgrep`/`pkill`)
  entrou no sistema base explícito da imagem.

## Capacidades declaradas

O manifesto do driver declara `mam`, `carbons`,
`stream_management` e `dialback` verdadeiros e
`websocket` falso (a coreografia não pede a via
WebSocket pra servidor). O `direct_tls` é declarado
verdadeiro **se** o 23.10 pinado aceitar o listener de
TLS direto na forma da XEP-0368 — é o primeiro fato do
spike de implementação deste ticket; se o pinado
recusar, o manifesto declara falso e o fato fica
registrado aqui e no laudo, sem remendo silencioso.

## Contas: a via decidida por medição

O `prosodyctl register` dos irmãos é escrita offline
no diretório de dados; o `ejabberdctl register` cobra
o nó no ar. Duas vias, nesta ordem, decididas por um
spike medido no começo da implementação — não por
presunção:

1. `ejabberdctl` em contêiner irmão contra o nó vivo:
   nome de nó explícito igual dos dois lados e o
   cookie do Erlang num arquivo do diretório da
   instância, montado nos dois contêineres — a
   distribuição Erlang anda sobre a rede host da
   bancada, que é o modelo de rede dela.
2. Recusada a distribuição pelo ambiente, registro em
   banda (XEP-0077, `mod_register`) pelo próprio
   driver, no fio: conta duplicada responde 409 e
   vira `ERR_CONTA`, como o contrato cobra.

A suíte de contrato é o juiz: o item criar-conta (cria;
duplicar é `ERR_CONTA`) passa ou não passa, e a via
vencedora fica registrada nesta página e no laudo. A
conta de serviço da consulta de disco nasce pela
mesma via que vencer.

## As trilhas

- `contrato:ejabberd` — a suíte de contrato inteira
  contra o driver, em teste de integração no molde
  dos irmãos;
- `c2s:ejabberd` — o roteiro C1–C8 com o agente
  validador, no molde do `c2s:prosody`; adaptação que
  o ejabberd pedir é medida e nomeada no roteiro,
  nunca presumida;
- `s2s:ejabberd` — o roteiro do peer roteirizado no
  molde do `s2s:prosody`: o peer conecta, autentica
  por EXTERNAL e entrega mensagem em conta local.

Divergência medida no ejabberd é fato registrado —
célula nomeada na matriz e evidência no pacote. O
ejabberd é projeto de fora (ProcessOne): divergência
dele não vira conserto nesta frente nem ticket em
repo da casa; fica como fato, com a evidência.

## Fechamento da dívida de mutação (#46) — desenho

O restante do diff do #7: o fluxo do driver em
`src/ejabberd.rs` avaliado nas linhas de unidade e
lenta (`tests/ejabberd.rs` inteiro, em shards, com
`TMPDIR` em tmpfs dedicado — a armadilha medida no
#28), e a fatia de `rodada/mod.rs` nas linhas
rápidas. As fatias de `rodada/c2s.rs` e
`rodada/s2s.rs` do diff do #7 foram cobertas pela
avaliação integral dos dois arquivos no #28.

**Resultado (fechamento do #46).**
`src/ejabberd.rs` — 62 mutantes: 46 pegos (linhas
de unidade e lenta somadas; os de construção e de
TLS que a ferramenta classifica como timeout são
detecções por não-terminação), 13 inviáveis e 3
nomeados: `conferir_imagem → Ok(())` (pular a
conferência só é observável com uma imagem de
rótulo errado; a bancada só tem a certa — as outras
três formas da guarda, incluindo `→true` e
`==`→`!=`, morreram na linha lenta), o `<`→`<=` do
sorteio de portas em `subir_instancia` (sorteia a
quinta porta e o contrato observável — quatro
distintas — não muda) e o `>`→`==` do prazo de
espera das portas (a igualdade de instantes nunca
ocorre; o laço conecta antes de consultar o prazo,
e os irmãos `>→<` e `>→>=` morreram). A unidade
nova do arquivo (pem byte a byte, porta ligável,
logs enumerados, rabo do log) matou 8 que a linha
rápida do #7 não alcançava.
`src/rodada/mod.rs` — 57 mutantes: 48 pegos (três
deles provados à mão depois de a ferramenta os
classificar como timeout sob carga), 9 inviáveis,
0 nomeados; o arquivo ganhou a primeira suíte de
unidade dele (rótulos, detalhes, nomes, primeira
falha, código de saída, teto exato da repetição,
parada do roteiro, placar e o detalhe no pacote).
