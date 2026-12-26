# Matriz consolidada de resultados

Visão viva do instrumento, gerada pelo runner a partir dos pacotes publicados em `docs/sessions/`. Os pacotes são a prova e não são alterados pela consolidação.

## Contagem

- Pacotes lidos: 2
- Trilhas: 5
- Funções: 20
- Células na visão atual: 28
- Entradas no histórico: 36
- Visão atual — divergência nomeada (burburinho#68): 1
- Visão atual — passa: 27

## Visão atual

| função | c2s:burburinho | c2s:prosody | contrato:falso | s2s:federacao | s2s:federacao-le |
|---|---|---|---|---|---|
| capacidades-declaradas | — | — | passa · 2026-12-25 · [pacote](sessions/2026-12-25-matriz-viva/placar.md) | — | — |
| provisionar | — | — | passa · 2026-12-25 · [pacote](sessions/2026-12-25-matriz-viva/placar.md) | — | — |
| enderecos | — | — | passa · 2026-12-25 · [pacote](sessions/2026-12-25-matriz-viva/placar.md) | — | — |
| criar-conta | — | — | passa · 2026-12-25 · [pacote](sessions/2026-12-25-matriz-viva/placar.md) | — | — |
| disco | — | — | passa · 2026-12-25 · [pacote](sessions/2026-12-25-matriz-viva/placar.md) | — | — |
| logs | — | — | passa · 2026-12-25 · [pacote](sessions/2026-12-25-matriz-viva/placar.md) | — | — |
| desmontar | — | — | passa · 2026-12-25 · [pacote](sessions/2026-12-25-matriz-viva/placar.md) | — | — |
| pos-desmontagem | — | — | passa · 2026-12-25 · [pacote](sessions/2026-12-25-matriz-viva/placar.md) | — | — |
| C1 | passa · 2026-12-25 · [pacote](sessions/2026-12-25-inaugural/placar.md) | passa · 2026-12-25 · [pacote](sessions/2026-12-25-inaugural/placar.md) | — | — | — |
| C2 | passa · 2026-12-25 · [pacote](sessions/2026-12-25-inaugural/placar.md) | passa · 2026-12-25 · [pacote](sessions/2026-12-25-inaugural/placar.md) | — | — | — |
| C3 | passa · 2026-12-25 · [pacote](sessions/2026-12-25-inaugural/placar.md) | passa · 2026-12-25 · [pacote](sessions/2026-12-25-inaugural/placar.md) | — | — | — |
| C4 | passa · 2026-12-25 · [pacote](sessions/2026-12-25-inaugural/placar.md) | passa · 2026-12-25 · [pacote](sessions/2026-12-25-inaugural/placar.md) | — | — | — |
| C5 | passa · 2026-12-25 · [pacote](sessions/2026-12-25-inaugural/placar.md) | passa · 2026-12-25 · [pacote](sessions/2026-12-25-inaugural/placar.md) | — | — | — |
| C6 | passa · 2026-12-25 · [pacote](sessions/2026-12-25-inaugural/placar.md) | passa · 2026-12-25 · [pacote](sessions/2026-12-25-inaugural/placar.md) | — | — | — |
| C7 | divergência nomeada (burburinho#68) · 2026-12-25 · [pacote](sessions/2026-12-25-inaugural/placar.md) | passa · 2026-12-25 · [pacote](sessions/2026-12-25-inaugural/placar.md) | — | — | — |
| C8 | passa · 2026-12-25 · [pacote](sessions/2026-12-25-inaugural/placar.md) | passa · 2026-12-25 · [pacote](sessions/2026-12-25-inaugural/placar.md) | — | — | — |
| S1 | — | — | — | passa · 2026-12-25 · [pacote](sessions/2026-12-25-inaugural/placar.md) | — |
| S2 | — | — | — | passa · 2026-12-25 · [pacote](sessions/2026-12-25-inaugural/placar.md) | — |
| S3 | — | — | — | passa · 2026-12-25 · [pacote](sessions/2026-12-25-inaugural/placar.md) | — |
| S4 | — | — | — | — | passa · 2026-12-25 · [pacote](sessions/2026-12-25-inaugural/placar.md) |

## Histórico

| data | pacote | função | trilha | SUT | via | estado | evidência |
|---|---|---|---|---|---|---|---|
| 2026-12-25 | [2026-12-25-inaugural](sessions/2026-12-25-inaugural/placar.md) | C1 | c2s:burburinho | Burburinho (commit cf818663e775d1f97474cd550bfad1dc354f452a) | c2s | passa | alice=1 tentativa(s), bob=1 tentativa(s) — tentativas à mostra pela corrida do burburinho#65 |
| 2026-12-25 | [2026-12-25-inaugural](sessions/2026-12-25-inaugural/placar.md) | C2 | c2s:burburinho | Burburinho (commit cf818663e775d1f97474cd550bfad1dc354f452a) | c2s | passa | login por Direct TLS |
| 2026-12-25 | [2026-12-25-inaugural](sessions/2026-12-25-inaugural/placar.md) | C3 | c2s:burburinho | Burburinho (commit cf818663e775d1f97474cd550bfad1dc354f452a) | c2s | passa | roster mútuo em both; presença não vaza pra não-assinante |
| 2026-12-25 | [2026-12-25-inaugural](sessions/2026-12-25-inaugural/placar.md) | C4 | c2s:burburinho | Burburinho (commit cf818663e775d1f97474cd550bfad1dc354f452a) | c2s | passa | mensagem ida e volta ao vivo |
| 2026-12-25 | [2026-12-25-inaugural](sessions/2026-12-25-inaugural/placar.md) | C5 | c2s:burburinho | Burburinho (commit cf818663e775d1f97474cd550bfad1dc354f452a) | c2s | passa | bob saiu, recebeu da fila offline ao voltar |
| 2026-12-25 | [2026-12-25-inaugural](sessions/2026-12-25-inaugural/placar.md) | C6 | c2s:burburinho | Burburinho (commit cf818663e775d1f97474cd550bfad1dc354f452a) | c2s | passa | MAM responde com a conversa (3 resultados) |
| 2026-12-25 | [2026-12-25-inaugural](sessions/2026-12-25-inaugural/placar.md) | C7 | c2s:burburinho | Burburinho (commit cf818663e775d1f97474cd550bfad1dc354f452a) | c2s | divergência nomeada (burburinho#68) | C7-chegada: original entregue ao recurso de prioridade −1, sem cópia received (desenho documentado dele, contra RFC 6121 §8.5.2.1.1 e a coreografia C7); a cópia sent chega |
| 2026-12-25 | [2026-12-25-inaugural](sessions/2026-12-25-inaugural/placar.md) | C8 | c2s:burburinho | Burburinho (commit cf818663e775d1f97474cd550bfad1dc354f452a) | c2s | passa | retomada reenvia só a não confirmada (retomada em 1 tentativa(s)) |
| 2026-12-25 | [2026-12-25-inaugural](sessions/2026-12-25-inaugural/placar.md) | C1 | c2s:prosody | Prosody 0.12.4-1build3 (pinado) | c2s | passa | login STARTTLS (SCRAM-SHA-256) das duas pontas |
| 2026-12-25 | [2026-12-25-inaugural](sessions/2026-12-25-inaugural/placar.md) | C2 | c2s:prosody | Prosody 0.12.4-1build3 (pinado) | c2s | passa | login por Direct TLS (legacy_ssl) |
| 2026-12-25 | [2026-12-25-inaugural](sessions/2026-12-25-inaugural/placar.md) | C3 | c2s:prosody | Prosody 0.12.4-1build3 (pinado) | c2s | passa | roster mútuo em both; presença entregue ao assinante |
| 2026-12-25 | [2026-12-25-inaugural](sessions/2026-12-25-inaugural/placar.md) | C4 | c2s:prosody | Prosody 0.12.4-1build3 (pinado) | c2s | passa | mensagem ao vivo alice → bob |
| 2026-12-25 | [2026-12-25-inaugural](sessions/2026-12-25-inaugural/placar.md) | C5 | c2s:prosody | Prosody 0.12.4-1build3 (pinado) | c2s | passa | bob saiu, recebeu da fila offline ao voltar |
| 2026-12-25 | [2026-12-25-inaugural](sessions/2026-12-25-inaugural/placar.md) | C6 | c2s:prosody | Prosody 0.12.4-1build3 (pinado) | c2s | passa | MAM responde com a conversa (2 resultados) |
| 2026-12-25 | [2026-12-25-inaugural](sessions/2026-12-25-inaugural/placar.md) | C7 | c2s:prosody | Prosody 0.12.4-1build3 (pinado) | c2s | passa | cópia received no segundo recurso (prioridade −1) |
| 2026-12-25 | [2026-12-25-inaugural](sessions/2026-12-25-inaugural/placar.md) | C8 | c2s:prosody | Prosody 0.12.4-1build3 (pinado) | c2s | passa | retomada com h=1: nada reenviado, como confirmado |
| 2026-12-25 | [2026-12-25-inaugural](sessions/2026-12-25-inaugural/placar.md) | capacidades-declaradas | contrato:falso | driver falso (referência do contrato, em memória) | contrato | passa | manifesto adotado é o do pedido |
| 2026-12-25 | [2026-12-25-inaugural](sessions/2026-12-25-inaugural/placar.md) | criar-conta | contrato:falso | driver falso (referência do contrato, em memória) | contrato | passa | criou; duplicar é ERR_CONTA |
| 2026-12-25 | [2026-12-25-inaugural](sessions/2026-12-25-inaugural/placar.md) | desmontar | contrato:falso | driver falso (referência do contrato, em memória) | contrato | passa | prova=ProvaDesmontagem { processo_ausente: true, portas_livres: true, diretorio_removido: true } enderecos_pos=true conta_pos=true |
| 2026-12-25 | [2026-12-25-inaugural](sessions/2026-12-25-inaugural/placar.md) | disco | contrato:falso | driver falso (referência do contrato, em memória) | contrato | passa | info=<query xmlns='http://jabber.org/protocol/disco#info'><identity category='server' type='im' name='alfa.test'/><feature var='http://jabber.org/protocol/disco#info'/><feature var='http://jabber.org/protocol/disco#items'/><feature var='urn:xmpp:mam:2'/><feature var='urn:xmpp:carbons:2'/><feature var='urn:xmpp:sm:3'/><feature var='urn:xmpp:features:dialback'/></query> |
| 2026-12-25 | [2026-12-25-inaugural](sessions/2026-12-25-inaugural/placar.md) | enderecos | contrato:falso | driver falso (referência do contrato, em memória) | contrato | passa | enderecos=Enderecos { host: "127.0.0.1", c2s_starttls: Some(5222), c2s_direct_tls: Some(5223), s2s_starttls: Some(5269), s2s_direct_tls: Some(5270) } |
| 2026-12-25 | [2026-12-25-inaugural](sessions/2026-12-25-inaugural/placar.md) | logs | contrato:falso | driver falso (referência do contrato, em memória) | contrato | passa | 3 linhas, em ordem de instante |
| 2026-12-25 | [2026-12-25-inaugural](sessions/2026-12-25-inaugural/placar.md) | pos-desmontagem | contrato:falso | driver falso (referência do contrato, em memória) | contrato | passa | 4 linhas após desmontar |
| 2026-12-25 | [2026-12-25-inaugural](sessions/2026-12-25-inaugural/placar.md) | provisionar | contrato:falso | driver falso (referência do contrato, em memória) | contrato | passa | provisionou; o segundo provisionar é ERR_PROVISIONAMENTO |
| 2026-12-25 | [2026-12-25-inaugural](sessions/2026-12-25-inaugural/placar.md) | S1 | s2s:federacao | Prosody 0.12.4-1build3 (alfa.test) × Burburinho commit cf818663e775d1f97474cd550bfad1dc354f452a (beta.test), certificados completos | s2s | passa | disco#info+items dos dois lados pela via s2s (beta: info 419B, items 151B; alfa: info 494B, items 159B) |
| 2026-12-25 | [2026-12-25-inaugural](sessions/2026-12-25-inaugural/placar.md) | S2 | s2s:federacao | Prosody 0.12.4-1build3 (alfa.test) × Burburinho commit cf818663e775d1f97474cd550bfad1dc354f452a (beta.test), certificados completos | s2s | passa | mensagem cruzou nos dois sentidos com o from certo; logs: prosody: Dec 25 17:15:05 c2s5fc18774e8d0	info	Authenticated as alice@alfa.test \| prosody: Dec 25 17:15:07 alfa.test:saslauth	info	Accepting SASL EXTERNAL identity from beta.test |
| 2026-12-25 | [2026-12-25-inaugural](sessions/2026-12-25-inaugural/placar.md) | S3 | s2s:federacao | Prosody 0.12.4-1build3 (alfa.test) × Burburinho commit cf818663e775d1f97474cd550bfad1dc354f452a (beta.test), certificados completos | s2s | passa | assinatura e aceite nos dois sentidos; presença não vazou antes do aceite (sonda de 3 s) e cruzou nos dois sentidos depois |
| 2026-12-25 | [2026-12-25-inaugural](sessions/2026-12-25-inaugural/placar.md) | S4 | s2s:federacao-le | Prosody 0.12.4-1build3 (alfa.test) × Burburinho commit cf818663e775d1f97474cd550bfad1dc354f452a (beta.test), certificados estilo Let's Encrypt | s2s | passa | mensagem cruzou nos dois sentidos com o from certo; os dois lados em certificado estilo Let's Encrypt (só serverAuth); logs: prosody: Dec 25 17:15:23 c2s55690300a5b0	info	Authenticated as alice@alfa.test \| prosody: Dec 25 17:15:23 alfa.test:saslauth	info	Accepting SASL EXTERNAL identity from beta.test |
| 2026-12-25 | [2026-12-25-matriz-viva](sessions/2026-12-25-matriz-viva/placar.md) | capacidades-declaradas | contrato:falso | driver falso (referência do contrato, em memória) | contrato | passa | manifesto adotado é o do pedido |
| 2026-12-25 | [2026-12-25-matriz-viva](sessions/2026-12-25-matriz-viva/placar.md) | criar-conta | contrato:falso | driver falso (referência do contrato, em memória) | contrato | passa | criou; duplicar é ERR_CONTA |
| 2026-12-25 | [2026-12-25-matriz-viva](sessions/2026-12-25-matriz-viva/placar.md) | desmontar | contrato:falso | driver falso (referência do contrato, em memória) | contrato | passa | prova=ProvaDesmontagem { processo_ausente: true, portas_livres: true, diretorio_removido: true } enderecos_pos=true conta_pos=true |
| 2026-12-25 | [2026-12-25-matriz-viva](sessions/2026-12-25-matriz-viva/placar.md) | disco | contrato:falso | driver falso (referência do contrato, em memória) | contrato | passa | info=<query xmlns='http://jabber.org/protocol/disco#info'><identity category='server' type='im' name='alfa.test'/><feature var='http://jabber.org/protocol/disco#info'/><feature var='http://jabber.org/protocol/disco#items'/><feature var='urn:xmpp:mam:2'/><feature var='urn:xmpp:carbons:2'/><feature var='urn:xmpp:sm:3'/><feature var='urn:xmpp:features:dialback'/></query> |
| 2026-12-25 | [2026-12-25-matriz-viva](sessions/2026-12-25-matriz-viva/placar.md) | enderecos | contrato:falso | driver falso (referência do contrato, em memória) | contrato | passa | enderecos=Enderecos { host: "127.0.0.1", c2s_starttls: Some(5222), c2s_direct_tls: Some(5223), s2s_starttls: Some(5269), s2s_direct_tls: Some(5270) } |
| 2026-12-25 | [2026-12-25-matriz-viva](sessions/2026-12-25-matriz-viva/placar.md) | logs | contrato:falso | driver falso (referência do contrato, em memória) | contrato | passa | 3 linhas, em ordem de instante |
| 2026-12-25 | [2026-12-25-matriz-viva](sessions/2026-12-25-matriz-viva/placar.md) | pos-desmontagem | contrato:falso | driver falso (referência do contrato, em memória) | contrato | passa | 4 linhas após desmontar |
| 2026-12-25 | [2026-12-25-matriz-viva](sessions/2026-12-25-matriz-viva/placar.md) | provisionar | contrato:falso | driver falso (referência do contrato, em memória) | contrato | passa | provisionou; o segundo provisionar é ERR_PROVISIONAMENTO |
