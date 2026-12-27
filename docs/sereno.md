# O Sereno como sistema sob teste (ticket #13)

O Sereno é o bouncer XMPP da fábrica (repo
`lumen/sereno`): o serviço que segura a sessão XMPP
e o device OMEMO no servidor, sempre ligado, pro
Cochicho consumir por uma API própria (HTTP + JSON
+ SSE, spec em `docs/dev/api.md` e
`docs/openapi.yaml` do repo dele; desenho no
lauda#227 e lauda#249). Este ticket o traz pro
instrumento como sistema sob teste: a bancada sobe
o bouncer entre um cliente e um servidor — os dois
descartáveis — e mede a coreografia do bouncer.

Servidor real não é ambiente de teste: nada aqui
encosta no Prosody de produção.

## O artefato e o pino

O harness (`src/sereno.rs`) segue o desenho do
harness do Cochicho (#12): clone `--local` da fonte
irmã, checkout do commit pinado da `main` do
`lumen/sereno`, build na árvore de cache da bancada
(`~/.cache/e2e-xmpp-federation/sereno/<commit>/`),
a árvore viva nunca tocada. `E2E_SERENO_COMMIT`
sobrepõe o pino, como nos outros drivers.

Pino deste ciclo (remedição do #55):
`d23417a47a5cdc4bbccaa480b5248578b613fee4`
(o merge do sereno#17 na `main` do Sereno: o store
do sereno#8 e o transporte XMPP do sereno#9 estão
entregues e fechados, dentro deste commit).

## A sonda

`SondaSereno` é a medição do artefato como processo:
sobe o binário num diretório de bancada, captura
saída e código de saída, observa se ele fica de pé
como daemon e se abre alguma porta de escuta. É a
prova de subida e desmontagem do harness: processo
que nasceu é processo conferido morto no fim, e o
que ele fez (ou não fez) no intervalo é a evidência
das células.

## A trilha `c2s:cochicho-via-sereno`

A trilha deixa de ser declaração e passa a ser
execução: provisiona o Prosody descartável, sobe a
sonda do Sereno e tenta a coreografia do bouncer
(persistência de sessão, fan-out multi-device,
entrega após reconexão, queda e retomada dos dois
lados, OMEMO pelo bouncer). Cada função registra o
estado que a medição sustenta, com a evidência da
sonda no pacote.

### Estado da remedição (versão medida, #55)

Na versão pinada os dois alicerces já estão
entregues como módulos: o store (sereno#8,
fechado) e o transporte XMPP (sereno#9, fechado)
moram na árvore e têm suíte própria no repo do
Sereno. Mas o binário da `main` ainda só exercita
o boot do store e sai: abre o arquivo do store,
confere permissões, aplica migrações, imprime o
banner do store pronto e termina — não é daemon,
não abre porta, não segura sessão. O serviço
montado (a API da spec do sereno#14 servida sobre
o transporte, com a sessão do bouncer de pé) ainda
não existe, e essa implementação não tem ticket
aberto no repo do Sereno. Então a remedição
honesta é:

- **C1–C8 — `aguardando SUT`**, com a evidência
  medida da sonda no commit novo (banner do store
  pronto + saída imediata, exit 0, nenhuma escuta).
  O gate mudou de forma: não faltam mais store nem
  transporte — falta o serviço montado (API e
  sessão) que os use, sem ticket no repo do Sereno.
- **OM1–OM3 — `aguardando SUT`**: o OMEMO no modo
  Sereno é do bouncer por desenho (quem cifra é
  ele); sem o serviço montado não há device pra
  medir — e nada entra no placar como passe.

Registro do ciclo: os gates antigos (sereno#8 e
sereno#9) fecharam desde a estreia; o gate atual é
um só — o serviço (API + sessão) — e ele não tem
ticket aberto no repo do Sereno na data desta
medição. A coreografia completa via API depende
desse ticket nascer lá.

Quando o serviço existir, a mesma trilha mede a
coreografia de verdade, pelo adaptador que a spec
do Cochicho desenha (`SessaoSereno`) — o harness
deste ticket é o chão dessa medição, não um
substituto dela.

## Fora de escopo

- Sereno contra servidor real, em qualquer cenário.
- Corrigir ou implementar qualquer coisa no Sereno:
  achado vira ticket no `lumen/sereno`.
- A rodada do par (Cochicho × Sereno × Prosody e o
  registro da proibição de bancada ao vivo) é o
  ticket #14.

## Bancada ao vivo: proibida como rotina

Registro expresso do ticket #14 (a rodada de
aceite do par Sereno/Cochicho,
`docs/aceite-sereno-cochicho.md`): **teste ao vivo
contra o servidor real — o Prosody de produção — é
proibido como bancada de rotina do Sereno e do
Cochicho.** Servidor real não é ambiente de teste:
toda medição dos dois sistemas sob teste roda
contra servidores descartáveis deste instrumento,
como em todo o resto da bancada. Exceção só com
aval nomeado da Lumen, caso a caso, e fora deste
instrumento.

## Mutação do diff (ciclo #55, fase 7)

A mutação do diff contra a `main`, rodada com
cargo-mutants sobre a fatia do Sereno
(`--test sereno`), encontrou 1 único mutante:
`via_sereno -> Default::default()` em
`src/rodada/cochicho.rs:572` — **inviável**, porque
`TrilhaResultado` não implementa `Default` (o
mutante não compila, erro E0277). A linha de base
íntegra passou na mesma rodada. As trocas de texto
(pino e detalhe) não geram mutantes nesta
ferramenta.
