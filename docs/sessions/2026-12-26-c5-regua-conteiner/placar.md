# Placar da rodada 2026-12-26-c5-regua-conteiner

| função | c2s:prosody | c2s:burburinho |
|---|---|---|
| C1 | c2s · passa | c2s · passa |
| C2 | c2s · passa | c2s · passa |
| C3 | c2s · passa | c2s · passa |
| C4 | c2s · passa | c2s · passa |
| C5 | c2s · passa | c2s · passa |
| C6 | c2s · passa | c2s · passa |
| C7 | c2s · passa | c2s · passa |
| C8 | c2s · passa | c2s · passa |

## Trilha c2s:prosody — Prosody 0.12.4-1build3 (pinado)

- **C1** (c2s): passa — login STARTTLS (SCRAM-SHA-256) das duas pontas
- **C3** (c2s): passa — roster mútuo em both; presença entregue ao assinante
- **C4** (c2s): passa — mensagem ao vivo alice → bob
- **C5** (c2s): passa — bob saiu, recebeu da fila offline ao voltar (entrega na tentativa 1 de 5)
- **C6** (c2s): passa — MAM responde com a conversa (2 resultados)
- **C7** (c2s): passa — cópia received no segundo recurso (prioridade −1)
- **C8** (c2s): passa — retomada com h=1: nada reenviado, como confirmado
- **C2** (c2s): passa — login por Direct TLS (legacy_ssl)

## Trilha c2s:burburinho — Burburinho (commit 3d34b617e56784d068904f954b52b21a51d2941c)

- **C1** (c2s): passa — alice=1 tentativa(s), bob=1 tentativa(s) — tentativas à mostra pela corrida do burburinho#65
- **C3** (c2s): passa — roster mútuo em both; presença não vaza pra não-assinante
- **C4** (c2s): passa — mensagem ida e volta ao vivo
- **C5** (c2s): passa — bob saiu, recebeu da fila offline ao voltar (entrega na tentativa 1 de 5)
- **C6** (c2s): passa — MAM responde com a conversa (3 resultados)
- **C7** (c2s): passa — original no principal, cópia received no tablet, cópia sent ok
- **C8** (c2s): passa — retomada reenvia só a não confirmada (retomada em 1 tentativa(s))
- **C2** (c2s): passa — login por Direct TLS
