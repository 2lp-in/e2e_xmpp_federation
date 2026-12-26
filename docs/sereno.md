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

Pino deste ciclo:
`c1eba58ce8a7651b0f90e4ff87d6bb06c1331c90`
(a spec da API e do modelo de sessão, sereno#14/#15
fechados; o store é o sereno#8 e o transporte XMPP
é o sereno#9, os dois abertos).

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

### Estado de estreia (versão medida)

Na versão pinada o Sereno é o esqueleto do Dia
Zero: o binário imprime o banner e sai — não é
daemon, não abre porta, não segura sessão. A API da
spec (sereno#14) ainda não tem implementação, e os
dois alicerces dela estão abertos: o store
(sereno#8) e o transporte XMPP (sereno#9). Então a
estreia honesta é:

- **C1–C8 — `aguardando SUT`**, com a evidência
  medida da sonda (banner + saída imediata, exit 0,
  nenhuma escuta) em vez da declaração seca de
  antes. O gate é nomeado por função: sem transporte
  (sereno#9) não há sessão do bouncer contra o
  servidor; sem store (sereno#8) não há persistência
  pra medir.
- **OM1–OM3 — `aguardando SUT`**: o OMEMO no modo
  Sereno é do bouncer por desenho (quem cifra é
  ele); sem device implementado (sereno#8/#9), não
  há o que medir — e nada entra no placar como
  passe.

Registro do ciclo: a spec da API (sereno#14) diz
"pronta pra virar tickets de implementação", mas,
na data desta medição, o repo do Sereno ainda não
tem ticket da implementação da API em si — os
gates abertos são o store (sereno#8) e o transporte
(sereno#9). A coreografia completa via API depende
desse terceiro ticket nascer lá.

Quando o Sereno ganhar transporte e store, a mesma
trilha mede a coreografia de verdade, pelo
adaptador que a spec do Cochicho desenha
(`SessaoSereno`) — o harness deste ticket é o chão
dessa medição, não um substituto dela.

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
