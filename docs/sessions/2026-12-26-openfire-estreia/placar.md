# Placar da rodada 2026-12-26-openfire-estreia

| função | c2s:openfire | s2s:openfire |
|---|---|---|
| C1 | c2s · passa | — |
| C2 | c2s · passa | — |
| C3 | c2s · passa | — |
| C4 | c2s · passa | — |
| C5 | c2s · passa | — |
| C6 | c2s · não suportado (declarado) | — |
| C7 | c2s · divergência nomeada (e2e_xmpp_federation#8) | — |
| C8 | c2s · passa | — |
| S2 | — | s2s · passa |

## Trilha c2s:openfire — Openfire 5.1.2 (pinado)

- **C1** (c2s): passa — login STARTTLS (PLAIN sobre TLS) das duas pontas
- **C3** (c2s): passa — roster mútuo em both; presença entregue ao assinante
- **C4** (c2s): passa — mensagem ao vivo alice → bob
- **C5** (c2s): passa — bob saiu, recebeu da fila offline ao voltar (entrega na tentativa 1 de 5)
- **C6** (c2s): não suportado (declarado) — o Openfire 5.1.2 pinado não anuncia urn:xmpp:mam:* no disco#info (53 variáveis de feature medidas); MAM no Openfire é do plugin Monitoring, que o .deb oficial pinado não traz
- **C7** (c2s): divergência nomeada (e2e_xmpp_federation#8) — o Openfire 5.1.2 não gera carbon received pra mensagem endereçada ao JID bare: o controle positivo (JID completo alice@alfa.test/celular) gerou o carbon na mesma sessão, e a entrega do original ao recurso principal aconteceu — só a cópia pro segundo recurso não existe no caminho do bare
- **C8** (c2s): passa — retomada com h=1: nada reenviado, como confirmado
- **C2** (c2s): passa — login por Direct TLS

## Trilha s2s:openfire — Openfire 5.1.2 (pinado) × peer roteirizado

- **S2** (s2s): passa — EXTERNAL na ida; mensagem do peer entregue na conta local
