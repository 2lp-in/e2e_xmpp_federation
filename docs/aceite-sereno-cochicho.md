# A rodada de aceite do par Sereno/Cochicho (ticket #14)

O fechamento da onda 1: os dois clientes próprios
da fábrica provados de ponta a ponta pelo
instrumento, cada um no seu modo, contra
servidores descartáveis — nunca o real.

## As duas rodadas

Uma invocação do runner, um pacote de auditoria
(`docs/sessions/<data>-aceite-par/`), as duas
trilhas:

1. **`c2s:cochicho-via-sereno`** — Cochicho ×
   Sereno × Prosody descartável: o cliente via
   bouncer. Na versão medida dos dois SUTs
   (Cochicho no commit pinado do #12, Sereno no
   commit pinado do #13), o bouncer é o esqueleto
   do Dia Zero: a trilha executa (Prosody sobe, a
   sonda mede, tudo desmonta provado) e as células
   C1–C8 e OM1–OM3 registram `aguardando SUT` com a
   evidência da sonda e os gates sereno#8/#9.
2. **`c2s:cochicho×burburinho`** — Cochicho direto
   × Burburinho descartável: o cliente sem bouncer.
   Medição do #12, reconfirmada nesta rodada: não
   há transporte comum entre os dois (o Cochicho só
   fala WebSocket; o Burburinho declara
   BOSH/WebSocket no horizonte) — C1
   `não suportado (declarado)` e o resto
   `não executado` pela pré-condição.

O OMEMO local do modo direto já tem placar próprio
na trilha `c2s:cochicho×prosody` do #12 (OM1–OM3
`sem implementação`, gate lauda#270); esta rodada
não o remede — ela é o aceite do **par**, não uma
remedição das trilhas individuais.

## O registro expresso

Este ticket grava na documentação permanente dos
dois SUTs (`docs/sereno.md`, com remissão em
`docs/cochicho.md`) a proibição que fecha a onda:
**teste ao vivo contra o servidor real (o Prosody
de produção) é proibido como bancada de rotina de
Sereno e Cochicho**. Servidor real não é ambiente
de teste; exceção só com aval nomeado da Lumen,
caso a caso, e fora deste instrumento.

## Critério de aceite

- Pacote de auditoria mergeado com o placar
  completo das duas rodadas e a matriz consolidada
  regenerada.
- Cada estado fora de `passa` com o gate nomeado e
  ticket no repo dono já existente (sereno#8,
  sereno#9, lauda#270) — nenhum defeito novo foi
  medido nesta rodada; se um aparecer, vira ticket
  novo nomeado, nunca conserto aqui.
- Laudo ph9 com as quatro seções.

## Resultado (2026-12-26)

Rodada executada pelo runner com as duas trilhas,
pacote `docs/sessions/2026-12-26-aceite-par` (exit
0) e matriz regenerada (8 pacotes, 104 células na
visão atual: 38 passa, 35 aguardando SUT, 22 sem
implementação, 7 não executado, 2 não suportado
declarado):

- Via Sereno: C1–C8 e OM1–OM3 `aguardando SUT`,
  com a evidência da sonda do #13 e os gates
  sereno#8/#9.
- Direto × Burburinho: C1 `não suportado
  (declarado)` — sem transporte comum — e C2–C8
  `não executado` pela pré-condição.

Nenhum defeito novo medido; nenhum ticket novo
precisou nascer desta rodada.
