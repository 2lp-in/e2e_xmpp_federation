# Placar da rodada 2026-12-26-cochicho

| função | c2s:cochicho×prosody | c2s:cochicho×burburinho | c2s:cochicho-via-sereno |
|---|---|---|---|
| C1 | c2s · passa | c2s · não suportado (declarado) | c2s · aguardando SUT |
| C2 | c2s · não suportado (declarado) | c2s · não executado | c2s · aguardando SUT |
| C3 | c2s · passa | c2s · não executado | c2s · aguardando SUT |
| C4 | c2s · passa | c2s · não executado | c2s · aguardando SUT |
| C5 | c2s · passa | c2s · não executado | c2s · aguardando SUT |
| C6 | c2s · passa | c2s · não executado | c2s · aguardando SUT |
| C7 | c2s · passa | c2s · não executado | c2s · aguardando SUT |
| C8 | c2s · passa | c2s · não executado | c2s · aguardando SUT |
| OM1 | c2s · sem implementação | — | — |
| OM2 | c2s · sem implementação | — | — |
| OM3 | c2s · sem implementação | — | — |

## Trilha c2s:cochicho×prosody — Cochicho (cochicho-core do Lauda, commit 446499999e52) × Prosody 0.12.4-1build3 (pinado)

- **C1** (c2s): passa — login WebSocket (RFC 7395) pelo transporte do Cochicho: SCRAM-SHA-256 + bind, jid alice@alfa.test/celular; TLS do wss contra a CA da bancada
- **C2** (c2s): não suportado (declarado) — o cochicho-core só tem transporte WebSocket (spec de desenho do Lauda, §5; lib.rs do núcleo): login por Direct TLS em socket cru não é capacidade deste cliente
- **C3** (c2s): passa — roster mútuo em both pelo transporte do Cochicho; presença entregue ao assinante
- **C4** (c2s): passa — mensagem ao vivo nos dois sentidos, a da alice pelo transporte do Cochicho
- **C5** (c2s): passa — bob saiu, recebeu da fila offline ao voltar; a remetente é o Cochicho
- **C6** (c2s): passa — MAM responde com a conversa (3 resultados)
- **C7** (c2s): passa — cópia received no tablet e cópia sent conferidas, as duas sessões são Cochicho
- **C8** (c2s): passa — retomada pelo transporte do Cochicho: <resumed/> no conectar e só a não confirmada reenviada
- **OM1** (c2s): sem implementação — o device OMEMO não está na main do Lauda na versão medida: lauda#270 aberto, PR lauda#282 (head aec1333) não mergeado; o cochicho-core do commit pinado não tem módulo omemo
- **OM2** (c2s): sem implementação — o device OMEMO não está na main do Lauda na versão medida: lauda#270 aberto, PR lauda#282 (head aec1333) não mergeado; o cochicho-core do commit pinado não tem módulo omemo
- **OM3** (c2s): sem implementação — o device OMEMO não está na main do Lauda na versão medida: lauda#270 aberto, PR lauda#282 (head aec1333) não mergeado; o cochicho-core do commit pinado não tem módulo omemo

## Trilha c2s:cochicho×burburinho — Cochicho (cochicho-core do Lauda, commit pinado) × Burburinho (sem via WebSocket)

- **C1** (c2s): não suportado (declarado) — sem transporte comum: o Burburinho declara BOSH/WebSocket no horizonte (docs/desenho.md dele, decisão 5) e o Cochicho só fala WebSocket RFC 7395 (cochicho-core, lauda#269)
- **C2** (c2s): não executado — a trilha parou na pré-condição do C1: sem transporte comum
- **C3** (c2s): não executado — a trilha parou na pré-condição do C1: sem transporte comum
- **C4** (c2s): não executado — a trilha parou na pré-condição do C1: sem transporte comum
- **C5** (c2s): não executado — a trilha parou na pré-condição do C1: sem transporte comum
- **C6** (c2s): não executado — a trilha parou na pré-condição do C1: sem transporte comum
- **C7** (c2s): não executado — a trilha parou na pré-condição do C1: sem transporte comum
- **C8** (c2s): não executado — a trilha parou na pré-condição do C1: sem transporte comum

## Trilha c2s:cochicho-via-sereno — Cochicho via Sereno (bouncer sem implementação na versão medida)

- **C1** (c2s): aguardando SUT — o modo via Sereno depende do harness do bouncer (#13) e da implementação dele (sereno#8 store, sereno#9 transporte); a rodada do par é o #14
- **C2** (c2s): aguardando SUT — o modo via Sereno depende do harness do bouncer (#13) e da implementação dele (sereno#8 store, sereno#9 transporte); a rodada do par é o #14
- **C3** (c2s): aguardando SUT — o modo via Sereno depende do harness do bouncer (#13) e da implementação dele (sereno#8 store, sereno#9 transporte); a rodada do par é o #14
- **C4** (c2s): aguardando SUT — o modo via Sereno depende do harness do bouncer (#13) e da implementação dele (sereno#8 store, sereno#9 transporte); a rodada do par é o #14
- **C5** (c2s): aguardando SUT — o modo via Sereno depende do harness do bouncer (#13) e da implementação dele (sereno#8 store, sereno#9 transporte); a rodada do par é o #14
- **C6** (c2s): aguardando SUT — o modo via Sereno depende do harness do bouncer (#13) e da implementação dele (sereno#8 store, sereno#9 transporte); a rodada do par é o #14
- **C7** (c2s): aguardando SUT — o modo via Sereno depende do harness do bouncer (#13) e da implementação dele (sereno#8 store, sereno#9 transporte); a rodada do par é o #14
- **C8** (c2s): aguardando SUT — o modo via Sereno depende do harness do bouncer (#13) e da implementação dele (sereno#8 store, sereno#9 transporte); a rodada do par é o #14
