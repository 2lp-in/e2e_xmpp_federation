# Placar da rodada 2026-12-26-ejabberd-estreia

| função | c2s:ejabberd | s2s:ejabberd |
|---|---|---|
| C1 | c2s · passa | — |
| C2 | c2s · passa | — |
| C3 | c2s · passa | — |
| C4 | c2s · passa | — |
| C5 | c2s · passa | — |
| C6 | c2s · passa | — |
| C7 | c2s · passa | — |
| C8 | c2s · passa | — |
| S2 | — | s2s · passa |

## Trilha c2s:ejabberd — ejabberd 23.10-1 (pinado)

- **C1** (c2s): passa — login STARTTLS (SCRAM) das duas pontas
- **C3** (c2s): passa — roster mútuo em both; presença entregue ao assinante
- **C4** (c2s): passa — mensagem ao vivo alice → bob
- **C5** (c2s): passa — bob saiu, recebeu da fila offline ao voltar (entrega na tentativa 2 de 5)
- **C6** (c2s): passa — MAM responde com a conversa (3 resultados)
- **C7** (c2s): passa — cópia received no segundo recurso
- **C8** (c2s): passa — retomada com h=1: nada reenviado, como confirmado
- **C2** (c2s): passa — login por Direct TLS (listener tls do ejabberd_c2s)

## Trilha s2s:ejabberd — ejabberd 23.10-1 (pinado) × peer roteirizado

- **S2** (s2s): passa — EXTERNAL na ida; mensagem do peer entregue na conta local
