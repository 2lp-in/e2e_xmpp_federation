# Placar da rodada 2026-12-25-matriz-viva

| função | contrato:falso |
|---|---|
| capacidades-declaradas | contrato · passa |
| provisionar | contrato · passa |
| enderecos | contrato · passa |
| criar-conta | contrato · passa |
| disco | contrato · passa |
| logs | contrato · passa |
| desmontar | contrato · passa |
| pos-desmontagem | contrato · passa |

## Trilha contrato:falso — driver falso (referência do contrato, em memória)

- **capacidades-declaradas** (contrato): passa — manifesto adotado é o do pedido
- **provisionar** (contrato): passa — provisionou; o segundo provisionar é ERR_PROVISIONAMENTO
- **enderecos** (contrato): passa — enderecos=Enderecos { host: "127.0.0.1", c2s_starttls: Some(5222), c2s_direct_tls: Some(5223), s2s_starttls: Some(5269), s2s_direct_tls: Some(5270) }
- **criar-conta** (contrato): passa — criou; duplicar é ERR_CONTA
- **disco** (contrato): passa — info=<query xmlns='http://jabber.org/protocol/disco#info'><identity category='server' type='im' name='alfa.test'/><feature var='http://jabber.org/protocol/disco#info'/><feature var='http://jabber.org/protocol/disco#items'/><feature var='urn:xmpp:mam:2'/><feature var='urn:xmpp:carbons:2'/><feature var='urn:xmpp:sm:3'/><feature var='urn:xmpp:features:dialback'/></query>
- **logs** (contrato): passa — 3 linhas, em ordem de instante
- **desmontar** (contrato): passa — prova=ProvaDesmontagem { processo_ausente: true, portas_livres: true, diretorio_removido: true } enderecos_pos=true conta_pos=true
- **pos-desmontagem** (contrato): passa — 4 linhas após desmontar
