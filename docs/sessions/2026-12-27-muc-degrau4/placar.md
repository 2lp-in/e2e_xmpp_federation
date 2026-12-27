# Placar da rodada 2026-12-27-muc-degrau4

| função | c2s:burburinho-muc |
|---|---|
| MUC1 | c2s · passa |
| MUC2 | c2s · passa |
| MUC3 | c2s · passa |
| MUC4 | c2s · passa |
| MUC5 | c2s · passa |
| MUC6 | c2s · passa |
| MUC7 | c2s · passa |
| MUC8 | c2s · passa |

## Trilha c2s:burburinho-muc — Burburinho (commit f9d22e2f30cd98affda679b48dea41b2ef3e093d)

- **MUC1** (c2s): passa — serviço conference.alfa.test nos itens do domínio e anunciando MUC no disco#info
- **MUC2** (c2s): passa — alice e bob se veem como ocupantes; a saída do bob é anunciada
- **MUC3** (c2s): passa — sala persistente sobrevive sem ocupantes, segue listada e aceita entrada
- **MUC4** (c2s): passa — fala de grupo refletida pros ocupantes e histórico ao entrar com <delay>, em ordem
- **MUC5** (c2s): passa — sala só de membros recusa sem vínculo, o muc#admin concede, forbidden sem privilégio e kick 307 sem banir
- **MUC6** (c2s): passa — mediado entregue pela sala, recusa de volta, convite destrava a sala só de membros e direto intacto no 1:1
- **MUC7** (c2s): passa — MAM endereçado à sala devolve as falas à ocupante e forbidden sem conteúdo a quem saiu
- **MUC8** (c2s): passa — occupant-id igual na presença e na reflexão, estável entre sessões/recursos/nicks, distinto por sala e por ocupante, opaco
