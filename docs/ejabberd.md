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
    `mod_carbons`, `mod_mam`, `mod_offline`,
    `mod_ping` (o stream management é núcleo do
    ejabberd, sem módulo separado);
  - log em arquivo no diretório da instância — os
    logs do driver leem dele, com o instante como a
    ordem da linha, como nos irmãos.
- Os dados da instância (mnesia) moram na camada do
  contêiner: nascem e morrem com ele. A prova de
  desmontagem cobra os três fatos de sempre —
  contêiner ausente conferido pelo runtime, portas
  livres, diretório da instância removido — e os logs
  sobrevivem em memória pro pacote de auditoria.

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
