# Placar da rodada 2026-12-25-inaugural

| função | contrato:falso | c2s:prosody | c2s:burburinho | s2s:federacao | s2s:federacao-le |
|---|---|---|---|---|---|
| capacidades-declaradas | contrato · passa | — | — | — | — |
| provisionar | contrato · passa | — | — | — | — |
| enderecos | contrato · passa | — | — | — | — |
| criar-conta | contrato · passa | — | — | — | — |
| disco | contrato · passa | — | — | — | — |
| logs | contrato · passa | — | — | — | — |
| desmontar | contrato · passa | — | — | — | — |
| pos-desmontagem | contrato · passa | — | — | — | — |
| C1 | — | c2s · passa | c2s · passa | — | — |
| C2 | — | c2s · passa | c2s · passa | — | — |
| C3 | — | c2s · passa | c2s · passa | — | — |
| C4 | — | c2s · passa | c2s · passa | — | — |
| C5 | — | c2s · passa | c2s · passa | — | — |
| C6 | — | c2s · passa | c2s · passa | — | — |
| C7 | — | c2s · passa | c2s · divergência nomeada (burburinho#68) | — | — |
| C8 | — | c2s · passa | c2s · passa | — | — |
| S1 | — | — | — | s2s · passa | — |
| S2 | — | — | — | s2s · passa | — |
| S3 | — | — | — | s2s · passa | — |
| S4 | — | — | — | — | s2s · passa |

## Trilha contrato:falso — driver falso (referência do contrato, em memória)

- **capacidades-declaradas** (contrato): passa — manifesto adotado é o do pedido
- **provisionar** (contrato): passa — provisionou; o segundo provisionar é ERR_PROVISIONAMENTO
- **enderecos** (contrato): passa — enderecos=Enderecos { host: "127.0.0.1", c2s_starttls: Some(5222), c2s_direct_tls: Some(5223), s2s_starttls: Some(5269), s2s_direct_tls: Some(5270) }
- **criar-conta** (contrato): passa — criou; duplicar é ERR_CONTA
- **disco** (contrato): passa — info=<query xmlns='http://jabber.org/protocol/disco#info'><identity category='server' type='im' name='alfa.test'/><feature var='http://jabber.org/protocol/disco#info'/><feature var='http://jabber.org/protocol/disco#items'/><feature var='urn:xmpp:mam:2'/><feature var='urn:xmpp:carbons:2'/><feature var='urn:xmpp:sm:3'/><feature var='urn:xmpp:features:dialback'/></query>
- **logs** (contrato): passa — 3 linhas, em ordem de instante
- **desmontar** (contrato): passa — prova=ProvaDesmontagem { processo_ausente: true, portas_livres: true, diretorio_removido: true } enderecos_pos=true conta_pos=true
- **pos-desmontagem** (contrato): passa — 4 linhas após desmontar

## Trilha c2s:prosody — Prosody 0.12.4-1build3 (pinado)

- **C1** (c2s): passa — login STARTTLS (SCRAM-SHA-256) das duas pontas
- **C3** (c2s): passa — roster mútuo em both; presença entregue ao assinante
- **C4** (c2s): passa — mensagem ao vivo alice → bob
- **C5** (c2s): passa — bob saiu, recebeu da fila offline ao voltar
- **C6** (c2s): passa — MAM responde com a conversa (2 resultados)
- **C7** (c2s): passa — cópia received no segundo recurso (prioridade −1)
- **C8** (c2s): passa — retomada com h=1: nada reenviado, como confirmado
- **C2** (c2s): passa — login por Direct TLS (legacy_ssl)

## Trilha c2s:burburinho — Burburinho (commit cf818663e775d1f97474cd550bfad1dc354f452a)

- **C1** (c2s): passa — alice=1 tentativa(s), bob=1 tentativa(s) — tentativas à mostra pela corrida do burburinho#65
- **C3** (c2s): passa — roster mútuo em both; presença não vaza pra não-assinante
- **C4** (c2s): passa — mensagem ida e volta ao vivo
- **C5** (c2s): passa — bob saiu, recebeu da fila offline ao voltar
- **C6** (c2s): passa — MAM responde com a conversa (3 resultados)
- **C7** (c2s): divergência nomeada (burburinho#68) — C7-chegada: original entregue ao recurso de prioridade −1, sem cópia received (desenho documentado dele, contra RFC 6121 §8.5.2.1.1 e a coreografia C7); a cópia sent chega
- **C8** (c2s): passa — retomada reenvia só a não confirmada (retomada em 1 tentativa(s))
- **C2** (c2s): passa — login por Direct TLS

## Trilha s2s:federacao — Prosody 0.12.4-1build3 (alfa.test) × Burburinho commit cf818663e775d1f97474cd550bfad1dc354f452a (beta.test), certificados completos

- **S1** (s2s): passa — disco#info+items dos dois lados pela via s2s (beta: info 419B, items 151B; alfa: info 494B, items 159B)
- **S2** (s2s): passa — mensagem cruzou nos dois sentidos com o from certo; logs: prosody: Dec 25 17:15:05 c2s5fc18774e8d0	info	Authenticated as alice@alfa.test | prosody: Dec 25 17:15:07 alfa.test:saslauth	info	Accepting SASL EXTERNAL identity from beta.test
- **S3** (s2s): passa — assinatura e aceite nos dois sentidos; presença não vazou antes do aceite (sonda de 3 s) e cruzou nos dois sentidos depois

## Trilha s2s:federacao-le — Prosody 0.12.4-1build3 (alfa.test) × Burburinho commit cf818663e775d1f97474cd550bfad1dc354f452a (beta.test), certificados estilo Let's Encrypt

- **S4** (s2s): passa — mensagem cruzou nos dois sentidos com o from certo; os dois lados em certificado estilo Let's Encrypt (só serverAuth); logs: prosody: Dec 25 17:15:23 c2s55690300a5b0	info	Authenticated as alice@alfa.test | prosody: Dec 25 17:15:23 alfa.test:saslauth	info	Accepting SASL EXTERNAL identity from beta.test
