# O harness descartável do Openfire (ticket #8)

O terceiro servidor real do estágio R, de base Java: o
Openfire completa a onda 1 com três implementações sem
parentesco (Lua, Erlang, Java), que é o ponto da
matriz. Entra como harness da própria bancada —
contêiner descartável, configurado do zero a cada
provisionamento, direto no molde conteinerizado do
ticket #39 (ver `docs/conteineres.md`). Nenhum Openfire
fora da bancada é tocado.

## O artefato pinado

- Openfire **5.1.2** (pacote `.deb` oficial da Ignite
  Realtime, `openfire_5.1.2_all.deb`, sha256
  `354e14ebf80c03eee05649a43d52338a77797bb41529a4f1486c49e784119f9d`
  conferido byte a byte contra o arquivo antes de
  qualquer extração — divergência pararia o ciclo)
  como **imagem de contêiner** no storage local do
  runtime da bancada: `localhost/e2e-openfire:5.1.2`.
  Nada é puxado de registro nenhum e nada é instalado
  no sistema: a imagem nasce aqui, do conteúdo do
  pacote pinado mais a closure de JRE que ele não
  embute (`Depends: default-jre-headless (>= 17)`; a
  closure medida nesta VM é a do
  `openjdk-21-jre-headless`
  **21.0.13.1+2-1~24.04.1**), pela receita das imagens
  da bancada em `scripts/construir-imagens-bancada.sh`,
  que ganha a seção do Openfire neste ticket.
- Os rótulos `org.e2e.versao-pacote` e
  `org.e2e.versao-jre` da imagem são gravados dos
  metadados dos próprios `.deb` na construção, e o
  driver confere os dois no provisionar, recusando
  versão diferente com `ERR_PROVISIONAMENTO` — o fail
  fast dos drivers irmãos.
- Por que o `.deb` oficial do projeto e não a imagem
  oficial dele: a bancada é hermética por desenho
  (#39) — toda imagem nasce na casa, de artefato
  pinado com hash registrado e versão conferida por
  rótulo. A extração e o processamento do artefato
  foram autorizados nominalmente pela Lumen em
  2026-12-26, depois do bloqueio registrado no
  comentário 27850 deste ticket.

## O mapa do pacote (medido do `.deb`)

- `OPENFIRE_HOME=/usr/share/openfire`; os lançadores
  são `bin/openfire.sh`, que pede `JAVA_HOME` explícito
  (a bancada o fixa pro JRE da imagem,
  `/usr/lib/jvm/java-21-openjdk-amd64`, sem depender de
  `update-alternatives`).
- A configuração mora em `/etc/openfire` (o
  `conf/` do home é symlink pra lá), os depósitos de
  segurança em `/etc/openfire/security` (o
  `resources/security` aponta pra lá: `keystore`,
  `truststore`, `client.truststore`), o banco
  embarcado em `/var/lib/openfire/embedded-db`, os
  plugins em `/var/lib/openfire/plugins` e os logs em
  `/var/log/openfire` — tudo symlink do pacote.
- **Armadilha medida no spike:** o plugin `admin` — o
  console web inteiro, incluído o assistente de setup —
  mora desempacotado em `/var/lib/openfire/plugins/admin`
  no próprio `.deb` (o plugin `search` também). Montar
  um diretório vazio sobre `/var/lib/openfire` inteiro
  apaga os dois: a JVM sobe, o banner sai, a thread
  principal morre sem nenhum listener e só resta o erro
  repetido de 20 em 20 s do `PluginMonitor`
  (`NoSuchElementException` em
  `ArrayDeque.getFirst`). Por isso a instância monta
  **subdiretórios**, nunca o pai: `conf` sobre
  `/etc/openfire`, `db` sobre
  `/var/lib/openfire/embedded-db`, `logs` sobre
  `/var/log/openfire` — e **nada** sobre `plugins`: o
  estado de plugin morre com o contêiner, que é
  descartável mesmo. Com as três montagens, o console
  respondeu 200 em ~9 s no spike.

## A instância

- Um contêiner por provisionamento, com o Openfire em
  primeiro plano como processo principal
  (`bin/openfire.sh`).
- Portas sorteadas pela bancada, como nos irmãos, e
  gravadas **antes da primeira subida** como
  propriedades XML no `openfire.xml` da instância —
  rota medida de ponta a ponta no spike, com as
  portas padrão (5222) provadas apagadas e as
  sorteadas provadas acesas:
  - console: `adminConsole/port` e
    `adminConsole/securePort`;
  - c2s STARTTLS: `xmpp.socket.plain.port`
    (padrão 5222); c2s TLS direto:
    `xmpp.socket.ssl.port` (padrão 5223);
  - s2s: `xmpp.server.socket.port` (padrão 5269);
    s2s TLS direto: `xmpp.server.socket.ssl.port`.
  Os nomes das propriedades XMPP foram lidos das
  classes do próprio artefato pinado
  (`ConnectionManagerImpl`/`ConnectionSettings`), não
  de documentação externa.
- Certificados: a folha da CA da bancada entra no
  `keystore` da instância e a CA nos dois trust
  stores, gerados por contêiner descartável irmão com
  as ferramentas da própria imagem (`keytool` do JRE e
  `openssl` do sistema base) — entrar no contêiner da
  instância pediria `setns`, recusada pelo ambiente
  (ticket #39). Os formatos seguem os dos depósitos
  que o pacote entrega, medidos pela magia dos
  arquivos: `keystore` e `client.truststore` em JKS,
  `truststore` em PKCS12.

## O setup automatizado: a rota HTTP venceu (medido)

O Openfire nasce pedindo o assistente web de primeira
execução; administração manual recorrente está fora do
escopo do ticket. As duas rotas candidatas foram
medidas no spike e **a rota 1 venceu de ponta a
ponta**; a rota 2 (pré-semear configuração e banco)
foi recusada sem precisar ser tentada até o fim — o
motivo fica registrado aqui e no laudo.

O fluxo vencedor, com sessão por cookies e token
`csrf` novo a cada página (extraído do formulário
recém-buscado, nunca reusado):

1. `GET /setup/index.jsp` → submeter como GET:
   `localeCode=en`, `csrf`, `save=Continue` (o
   formulário é GET e o botão é `save`; POST não
   avança).
2. `POST /setup/setup-host-settings.jsp`:
   `domain=<domínio>`, `fqdn=<domínio>`,
   `embeddedPort`/`securePort` (as portas sorteadas do
   console), `encryptionAlgorithm=Blowfish`, `csrf`,
   `continue=Continue`.
3. `GET /setup/setup-datasource-settings.jsp` como
   GET: `mode=embedded`, `next=true`, `csrf`,
   `continue=Continue` (formulário GET).
4. `POST /setup/setup-profile-settings.jsp`:
   `mode=default`, `csrf`, `continue=Continue`.
5. `POST /setup/setup-admin-settings.jsp`:
   **`password=admin` (campo hidden da senha atual —
   sem ele o POST não avança)**, `email`,
   `newPassword`, `newPasswordConfirm`, `csrf`,
   `continue=Continue` → cai em `setup-finished.jsp`.

Depois do setup, as portas XMPP sorteadas abrem e o
`GET /` passa a dar a tela de login. A senha do admin
é a `newPassword` do passo 5 — medido em corrida
limpa: o primeiro login com ela abre o console
("Server Settings"); leituras anteriores que
sugeriam a senha padrão eram artefato de sessão já
aberta. O driver entra com a senha configurada e só
aceita o console com a página interna servida, sem
sessão válida ele vê o redirecionamento pro login.

Como o repo não tem dependência HTTP, o driver fala
com o console por um cliente HTTP mínimo próprio
(sockets crus, cookies e formulários) — o mesmo
cliente serve o assistente, o login e a criação de
contas.

## Contas: o console venceu (medido)

A via de criar conta é a **página de usuários do
console**, medida no spike: `GET /user-create.jsp`
(formulário GET) com `csrf`, `username`, `name`,
`email`, `password`, `passwordConfirm`,
`create=Create User` → sucesso redireciona pra
`/user-properties.jsp?success=true&username=<u>` com
"New user created successfully". **Duplicada:** a
resposta volta pra `user-create.jsp` com o texto
"already exists" na página — é o sinal que o driver
traduz pra `ERR_CONTA`, como o contrato cobra. A
conta de serviço da consulta de disco nasce pela
mesma via. O registro em banda (XEP-0077) é anunciado
nas features pré-auth, mas não é a via usada: a do
console venceu e uma via só é a regra da casa.

## SASL: o fato medido e a decisão

O Openfire 5.1.2 pinado **não anuncia SCRAM-SHA-256**
(medido nas features pré-auth da 5222 e no log de
subida). Os mecanismos registrados são ANONYMOUS,
PLAIN, DIGEST-MD5, CRAM-MD5, SCRAM-SHA-1,
SCRAM-SHA-1-PLUS, JIVE-SHAREDSECRET, GSSAPI e
EXTERNAL; os anunciados na stream são PLAIN,
SCRAM-SHA-1, CRAM-MD5, DIGEST-MD5 e SCRAM-SHA-1-PLUS.

O agente validador exigia SCRAM-SHA-256 e só. A
decisão, registrada aqui e no laudo: **estender o
agente com PLAIN apenas sobre TLS já estabelecido**
— o fluxo do agente sempre autentica depois do
STARTTLS ou do TLS direto, nunca em claro — e dar o
mesmo fallback à consulta de disco do driver do
Prosody, que só dispara quando SCRAM-SHA-256 não é
anunciado (sem mudança de comportamento pros
servidores atuais, que anunciam SCRAM-SHA-256 e
seguem pelo caminho de sempre). A alternativa
SCRAM-SHA-1 foi recusada: exigiria uma crate `sha1`
fora do `Cargo.lock`, e a rede de crates é risco
medido em frentes anteriores desta bancada. PLAIN
sobre TLS é o mecanismo que o próprio servidor
oferece pra esse transporte e a medição provou a
autenticação de ponta a ponta (auth, bind e disco)
no spike.

## Capacidades declaradas (medidas)

O manifesto do driver declara o que o artefato pinado
tem, medido no servidor provisionado — nunca o que a
documentação promete. A medição de referência: o
`disco#info` do domínio devolveu **53 variáveis de
feature** e os itens `search`, `proxy`, `pubsub` e
`conference`:

- `carbons`: **verdadeiro** — `urn:xmpp:carbons:2`
  está no disco medido. Com um fato medido a mais,
  que vira a divergência nomeada da célula C7: os
  carbons `sent` e `received` são gerados, mas o
  `received` só quando a mensagem é endereçada ao
  **JID completo** — pra mensagem ao **JID bare** (a
  forma da coreografia C7), a entrega ao recurso
  principal acontece e a cópia pro segundo recurso
  não é gerada. Medido com controle positivo na
  mesma sessão (JID completo gerou o carbon; o bare,
  nas prioridades −1 e 0, não gerou). A célula C7 da
  trilha registra a divergência com o controle como
  evidência — fato do artefato, registrado neste
  ticket, sem conserto nesta frente (o Openfire é
  projeto de fora);
- `stream_management`: **verdadeiro** — as features
  pós-auth anunciam `urn:xmpp:sm:2` e `urn:xmpp:sm:3`;
- `mam`: **falso** — nenhuma variável `urn:xmpp:mam:*`
  no disco medido. No Openfire, MAM vem do plugin
  Monitoring, que o `.deb` pinado não traz (só traz
  `admin` e `search`). A célula C6 da trilha c2s é
  declarada `não suportado (declarado)` com esta
  evidência — fato do artefato, não divergência;
- `websocket`: **falso** — o `.deb` pinado não traz
  plugin de WebSocket e o driver não oferece porta
  RFC 7395;
- `direct_tls`: **verdadeiro** — os listeners de TLS
  direto c2s e s2s sobem nas portas sorteadas
  (`xmpp.socket.ssl.port`,
  `xmpp.server.socket.ssl.port`), medidos no spike;
- `dialback`: pelo anúncio real do servidor
  provisionado, conferido na rodada s2s.

## As trilhas

- `contrato:openfire` — a suíte de contrato inteira
  contra o driver, em teste de integração no molde
  dos irmãos;
- `c2s:openfire` — o roteiro C1–C8 com o agente
  validador, no molde do `c2s:ejabberd`; a célula C6
  (MAM) nasce `não suportado (declarado)` pela
  medição acima, e qualquer outra adaptação que o
  Openfire pedir é medida e nomeada no roteiro, nunca
  presumida;
- `s2s:openfire` — o roteiro do peer roteirizado no
  molde do `s2s:ejabberd`: o peer conecta, autentica
  por EXTERNAL e entrega mensagem em conta local.

## Fechamento da dívida de mutação (#48) — desenho

O restante do diff do #8: `src/openfire.rs` nas
linhas de unidade (as funções puras do cliente HTTP
mínimo primeiro) e lenta (`tests/openfire.rs`, em
shards, `TMPDIR` em tmpfs dedicado); os mutantes de
`autenticar`/`autenticar_plain` do agente
verificados à mão contra as trilhas que os exercem
(o PLAIN sobre TLS é o daqui); e os dois de
`uso`/`main` do runner cobertos pela avaliação
integral do #28.

**Resultado (fechamento do #48).**
`src/openfire.rs` — 161 mutantes: 136 pegos
(linhas de unidade e lenta somadas), 22 inviáveis
e 3 nomeados: o `>`→`==` do prazo de espera das
portas em `subir_instancia` (a família dos prazos:
o laço conecta antes de consultar o prazo e a
igualdade de instantes nunca ocorre), e dois
equivalentes provados — o `+`→`*` do fim de tag em
`campos_input` (o byte a mais é o `>`, que nenhuma
leitura de atributo usa) e o `<`→`<=` da guarda de
truncamento em `deschuncar` (nos três casos —
menor, igual, maior — os dois operadores devolvem
a mesma saída; a guarda existe pra não fatiar além
do fim). A unidade nova cobriu as fronteiras do
cliente HTTP (chunked que fecha exato, resposta
que só deschunca quando o valor diz `chunked`,
URL nos quatro formatos, o braço do espaço em
`url_codificar`) e a família dos drivers.
`src/agente/mod.rs`, família
`autenticar`/`autenticar_plain` — 7 mutantes: 6
mortos à mão (os de SCRAM contra a trilha do
Prosody; os de PLAIN e o `!` do fallback contra a
trilha daqui, que é a que exerce PLAIN sobre TLS)
e 1 nomeado: o `!` da guarda de `conferir_sucesso`
— sem ele, a conferência da assinatura do servidor
é pulada quando o `<success>` vem com conteúdo e
tentada quando vem vazio; discriminar exige um
servidor que minta a assinatura ou a omita, o que
a bancada caixa-preta não injeta com SUTs reais.

Divergência medida no Openfire é fato registrado —
célula nomeada na matriz e evidência no pacote. O
Openfire é projeto de fora (Ignite Realtime):
divergência dele não vira conserto nesta frente nem
ticket em repo da casa; fica como fato, com a
evidência.
