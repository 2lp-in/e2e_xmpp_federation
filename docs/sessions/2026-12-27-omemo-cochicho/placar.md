# Placar da rodada 2026-12-27-omemo-cochicho

| função | c2s:cochicho×prosody | c2s:cochicho-protoxeps |
|---|---|---|
| C1 | c2s · passa | — |
| C2 | c2s · não suportado (declarado) | — |
| C3 | c2s · passa | — |
| C4 | c2s · passa | — |
| C5 | c2s · passa | — |
| C6 | c2s · passa | — |
| C7 | c2s · passa | — |
| C8 | c2s · passa | — |
| CI1 | — | c2s · sem implementação |
| CI2 | — | c2s · sem implementação |
| CI3 | — | c2s · sem implementação |
| CI4 | — | c2s · sem implementação |
| CI5 | — | c2s · sem implementação |
| CI6 | — | c2s · sem implementação |
| CI7 | — | c2s · sem implementação |
| CL1 | — | c2s · sem implementação |
| CL2 | — | c2s · sem implementação |
| CL3 | — | c2s · sem implementação |
| FV1 | — | c2s · sem implementação |
| FV2 | — | c2s · sem implementação |
| FV3 | — | c2s · sem implementação |
| FV4 | — | c2s · sem implementação |
| FV5 | — | c2s · sem implementação |
| FV6 | — | c2s · sem implementação |
| OM1 | c2s · passa | — |
| OM2 | c2s · passa | — |
| OM3 | c2s · passa | — |
| SC1 | — | c2s · sem implementação |
| SV1 | — | c2s · sem implementação |
| SV2 | — | c2s · sem implementação |

## Trilha c2s:cochicho×prosody — Cochicho (cochicho-core do Lauda, commit e822966e901e) × Prosody 0.12.4-1build3 (pinado)

- **C1** (c2s): passa — login WebSocket (RFC 7395) pelo transporte do Cochicho: SCRAM-SHA-256 + bind, jid alice@alfa.test/celular; TLS do wss contra a CA da bancada
- **C2** (c2s): não suportado (declarado) — o cochicho-core só tem transporte WebSocket (spec de desenho do Lauda, §5; lib.rs do núcleo): login por Direct TLS em socket cru não é capacidade deste cliente
- **C3** (c2s): passa — roster mútuo em both pelo transporte do Cochicho; presença entregue ao assinante
- **C4** (c2s): passa — mensagem ao vivo nos dois sentidos, a da alice pelo transporte do Cochicho
- **C5** (c2s): passa — bob saiu, recebeu da fila offline ao voltar; a remetente é o Cochicho
- **C6** (c2s): passa — MAM responde com a conversa (3 resultados)
- **C7** (c2s): passa — cópia received no tablet e cópia sent conferidas, as duas sessões são Cochicho
- **C8** (c2s): passa — retomada pelo transporte do Cochicho: <resumed/> no conectar e só a não confirmada reenviada
- **OM1** (c2s): passa — device 1001832544 da alice publicado via PEP pelo caminho do conflict (devicelist sem-opcoes-apos-conflict, bundle com-opcoes); devicelist e bundle legíveis por terceiro no fio
- **OM2** (c2s): passa — a alice leu a devicelist do bob (432106088, publish com-opcoes) mesmo com o item sob id arbitrário, registrou o bundle e abriu a sessão X3DH — nenhum device sem sessão
- **OM3** (c2s): passa — sessão OMEMO ponta a ponta: a alice cifrou pro device 432106088 do bob (cobertura [432106088]), o fio só mostrou <encrypted> no namespace legado e a ponta do bob decifrou o texto idêntico

## Trilha c2s:cochicho-protoxeps — Cochicho via Lauda (censo de ProtoXEPs, com o harness do #12)

- **CL1** (c2s): sem implementação — harness do Cochicho entregue (#12); nenhum namespace urn:xmpp:isacloud:* no cochicho-core do commit pinado da main do Lauda e lauda#283 aberto (censo de 2026-12-26)
- **CL2** (c2s): sem implementação — harness do Cochicho entregue (#12); nenhum namespace urn:xmpp:isacloud:* no cochicho-core do commit pinado da main do Lauda e lauda#283 aberto (censo de 2026-12-26)
- **CL3** (c2s): sem implementação — harness do Cochicho entregue (#12); nenhum namespace urn:xmpp:isacloud:* no cochicho-core do commit pinado da main do Lauda e lauda#283 aberto (censo de 2026-12-26)
- **FV1** (c2s): sem implementação — harness do Cochicho entregue (#12); nenhum namespace urn:xmpp:isacloud:* no cochicho-core do commit pinado da main do Lauda e lauda#284 aberto (censo de 2026-12-26)
- **FV2** (c2s): sem implementação — harness do Cochicho entregue (#12); nenhum namespace urn:xmpp:isacloud:* no cochicho-core do commit pinado da main do Lauda e lauda#284 aberto (censo de 2026-12-26)
- **FV3** (c2s): sem implementação — harness do Cochicho entregue (#12); nenhum namespace urn:xmpp:isacloud:* no cochicho-core do commit pinado da main do Lauda e lauda#284 aberto (censo de 2026-12-26)
- **FV4** (c2s): sem implementação — harness do Cochicho entregue (#12); nenhum namespace urn:xmpp:isacloud:* no cochicho-core do commit pinado da main do Lauda e lauda#284 aberto (censo de 2026-12-26)
- **FV5** (c2s): sem implementação — harness do Cochicho entregue (#12); nenhum namespace urn:xmpp:isacloud:* no cochicho-core do commit pinado da main do Lauda e lauda#284 aberto (censo de 2026-12-26)
- **FV6** (c2s): sem implementação — harness do Cochicho entregue (#12); nenhum namespace urn:xmpp:isacloud:* no cochicho-core do commit pinado da main do Lauda e lauda#284 aberto (censo de 2026-12-26)
- **CI1** (c2s): sem implementação — harness do Cochicho entregue (#12); nenhum namespace urn:xmpp:isacloud:* no cochicho-core do commit pinado da main do Lauda e lauda#285 aberto (censo de 2026-12-26)
- **CI2** (c2s): sem implementação — harness do Cochicho entregue (#12); nenhum namespace urn:xmpp:isacloud:* no cochicho-core do commit pinado da main do Lauda e lauda#285 aberto (censo de 2026-12-26)
- **CI3** (c2s): sem implementação — harness do Cochicho entregue (#12); nenhum namespace urn:xmpp:isacloud:* no cochicho-core do commit pinado da main do Lauda e lauda#285 aberto (censo de 2026-12-26)
- **CI4** (c2s): sem implementação — harness do Cochicho entregue (#12); nenhum namespace urn:xmpp:isacloud:* no cochicho-core do commit pinado da main do Lauda e lauda#285 aberto (censo de 2026-12-26)
- **CI5** (c2s): sem implementação — harness do Cochicho entregue (#12); nenhum namespace urn:xmpp:isacloud:* no cochicho-core do commit pinado da main do Lauda e lauda#285 aberto (censo de 2026-12-26)
- **CI6** (c2s): sem implementação — harness do Cochicho entregue (#12); nenhum namespace urn:xmpp:isacloud:* no cochicho-core do commit pinado da main do Lauda e lauda#285 aberto (censo de 2026-12-26)
- **CI7** (c2s): sem implementação — harness do Cochicho entregue (#12); nenhum namespace urn:xmpp:isacloud:* no cochicho-core do commit pinado da main do Lauda e lauda#285 aberto (censo de 2026-12-26)
- **SV1** (c2s): sem implementação — harness do Cochicho entregue (#12); nenhum namespace urn:xmpp:isacloud:* no cochicho-core do commit pinado da main do Lauda e lauda#286 aberto (censo de 2026-12-26)
- **SV2** (c2s): sem implementação — harness do Cochicho entregue (#12); nenhum namespace urn:xmpp:isacloud:* no cochicho-core do commit pinado da main do Lauda e lauda#286 aberto (censo de 2026-12-26)
- **SC1** (c2s): sem implementação — harness do Cochicho entregue (#12); nenhum namespace urn:xmpp:isacloud:* no cochicho-core do commit pinado da main do Lauda e lauda#287 aberto (censo de 2026-12-26)
