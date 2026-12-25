# Agente validador c2s: desenho de implementação

Documento permanente do ticket #3. A norma é a SPEC-001
(estágio P e coreografia c2s, passos C1–C8); este
documento registra como o agente se materializa em Rust.

## Princípio

O agente fala o protocolo **cru** por socket: stream
XML montado e lido por ele, sem biblioteca de cliente
XMPP por cima. Se uma asserção falha, a falha é do
servidor ou deste desenho — nunca de uma biblioteca
intermediária. Bibliotecas de **transporte e cripto**
(rustls, sha2/hmac/pbkdf2, base64) são permitidas e
usadas: elas não falam XMPP.

## Módulos (`src/agente/`)

- `stanza.rs` — leitura e escrita de stanzas sobre um
  stream: o leitor separa o stream XML em elementos de
  primeiro nível (stream:features, stanzas, elementos
  de negociação) por profundidade, sem DOM; o escritor
  monta as stanzas da coreografia por formato de texto
  com escape XML correto.
- `conexao.rs` — TCP + TLS: STARTTLS (stream em claro,
  `<starttls/>`, `<proceed/>`, subida rustls com SNI do
  domínio) e Direct TLS (rustls desde o primeiro byte);
  certificado validado contra a raiz da bancada que o
  chamador entrega (`ConfigConexao::raiz`), nunca contra
  as raízes do sistema.
- `scram.rs` — cliente SCRAM-SHA-256 (RFC 5802):
  client-first, prova, verificação da assinatura do
  servidor; nonce por `getrandom` via sistema (sem
  dependência nova: o crate já entra pelo rustls).
- `mod.rs` — o `Agente`: sessão estabelecida (JID
  completo, stream id do SM), a caixa de entrada de
  stanzas não solicitadas (presenças, mensagens, pushes
  de roster) com espera por predicado e prazo, e as
  operações da coreografia.

## Operações (uma por passo ou meio-passo da coreografia)

- `conectar_starttls` / `conectar_tls_direto` — C1/C2:
  negociação completa (features, SCRAM, bind com recurso
  pedido) e, quando pedido, `<enable/>` do XEP-0198 com
  `resume='true'`, guardando `previd`.
- `anunciar_presenca` / `esperar_presenca` — C3.
- `adicionar_roster` (item + subscribe),
  `aprovar_assinatura` (subscribed + subscribe de
  volta) — C3; pushes de roster são consumidos da caixa
  de entrada.
- `enviar_mensagem` / `esperar_mensagem` — C4/C5, com
  `from` conferido contra o JID esperado.
- `consultar_arquivo` (MAM, XEP-0313) — C6: IQ com
  `<query xmlns='urn:xmpp:mam:2'>` filtrando pelo JID da
  conversa; coleta os `<result>` até o `<fin>`, devolve
  os resultados crus e a contagem declarada.
- `ligar_carbons` — C7: IQ `<enable xmlns='urn:xmpp:carbons:2'/>`.
- `derrubar_sem_adeus` — C8: fecha o socket sem
  `</stream:stream>`, preservando o estado de SM.
- `retomar` — C8: conexão nova, `<resume previd h/>` no
  lugar do bind; devolve as stanzas reenviadas e exige
  `<resumed/>`.

Contadores do SM: toda stanza de saída (message,
presence, iq) incrementa o contador do cliente; `<a h>`
do servidor é respondido/conferido, e o `h` que o
agente declara na retomada é o número de stanzas que
ele **processou** — o servidor falso cobra exatamente
isso reenviando só a não confirmada.

## Saída estruturada e erros

Cada operação devolve `Result<_, ErroAgente>`; o erro
carrega o **passo nomeado** (`C1`…`C8` ou a operação) e
o código estável: `ERR_CONEXAO`, `ERR_TLS`, `ERR_STREAM`,
`ERR_SASL`, `ERR_BIND`, `ERR_SM`, `ERR_TIMEOUT_PASSO`,
`ERR_STANZA_INESPERADA`, `ERR_ASSERCAO` (a stanza chegou
mas o conteúdo desmente o passo). O runner (#10)
consome esses códigos pro placar; falha injetada no
servidor tem que aparecer no passo certo, e os testes
provam isso sabotando o servidor falso.

## O servidor falso dos testes (`tests/agente/`)

Servidor XMPP roteirizado **em processo**, sobre TCP
real com TLS real (certificado de CA de bancada gerado
por rcgen nos testes, um por domínio), falando o outro
lado de tudo que o agente faz:

- negociação de stream nas duas portas (STARTTLS e
  Direct TLS no mesmo listener desenhado duas vezes);
- SCRAM-SHA-256 de verdade no lado servidor (salt e
  iterações por conta, verificação da prova, assinatura
  do servidor) — senha errada reprova de verdade;
- bind, presença com broadcast só pra assinantes,
  roster em memória com pushes;
- roteamento de mensagens entre sessões, fila offline
  por conta, arquivo MAM das mensagens roteadas;
- carbons: cópia `<sent>` e `<received>` pros outros
  recursos da mesma conta com carbons ligados;
- SM: id de stream, contagem de stanzas, `<a/>` sob
  pedido `<r/>`, retomada por `previd` reenviando só as
  não confirmadas;
- **sabotagens nomeadas** pro aceite: cada teste de
  falha liga uma (`ScramAssinaturaErrada`,
  `MamSemFin`, `BindRecusado`, `CarbonsMudo`,
  `RetomadaPerdida`) e o agente tem que apontar o passo
  e o código certos.

O servidor falso **não** é um SUT e não entra na matriz:
ele é a ponta de bancada do estágio P pros testes do
próprio agente. O peer s2s roteirizado é o ticket #4.
