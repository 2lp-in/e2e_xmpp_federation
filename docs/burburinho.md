# O harness descartável do Burburinho (ticket #9)

O primeiro sistema sob teste de verdade do instrumento:
o Burburinho (servidor XMPP em Rust da fábrica, repo
`lumen/burburinho`) julgado por fora, pela bancada
externa — não pelas bancadas internas dele. Os roteiros
permanentes dele (`docs/aceite-v1.md` e
`docs/aceite-federacao.md` no repo dele) são a referência
do que a coreografia cobra; nada deles é copiado pra cá:
quem prova é o agente validador (#3) e o peer roteirizado
(#4), pelas portas públicas do servidor.

## O artefato: um commit, não um pacote

Diferente do Prosody (pacote pinado do sistema), o
artefato aqui é o **código-fonte num commit
identificado**:

- a fonte é localizada por `E2E_BURBURINHO_SRC` ou pelo
  clone irmão `../burburinho` (o layout da fábrica: os
  dois clones lado a lado em `~/workspace/gambi/`);
- o commit sob teste é o `HEAD` da fonte no momento do
  provisionamento, lido por `git rev-parse` e registrado
  no driver (`commit_sob_teste()`), junto do hash
  SHA-256 do binário construído;
- a construção acontece **fora** da árvore da fonte:
  `git clone --local` pra um cache da bancada
  (`~/.cache/e2e-xmpp-federation/burburinho/<commit>/`),
  checkout do commit exato e `cargo build` com
  `CARGO_TARGET_DIR` no cache. Clone local só transporta
  objetos commitados — a árvore de trabalho da fonte,
  que é frente viva de outro ciclo, nunca é tocada nem
  contamina o artefato; rebuild do mesmo commit é
  reaproveitado do cache.

## A instância

Um processo `burburinho serve` por provisionamento, com
diretório próprio sob o temporário do sistema:

- config TOML gerada pela bancada: `data_dir` da
  instância, as quatro portas sorteadas (c2s STARTTLS e
  Direct TLS, s2s STARTTLS e Direct TLS) e um `[[vhost]]`
  com o domínio do pedido, certificado e chave da CA da
  bancada e `federation = true`;
- contas pela via nativa dele: `burburinho --config
  <cfg> user add <jid>`, senha pela primeira linha do
  stdin, como a CLI dele manda;
- logs são o stdout/stderr do processo, capturados pra
  um arquivo da instância (o `coletar_logs` numera as
  linhas como instante, o mesmo contrato do Prosody);
- disco lido pela conta de serviço com o maquinário do
  agente (STARTTLS + SCRAM-SHA-256 + `disco#info`/
  `disco#items`) — a consulta é a mesma do driver do
  Prosody, compartilhada entre os dois drivers.

## Os dois problemas de borda — e as respostas da bancada

O Burburinho foi escrito pra produção, não pra bancada:
a loja de confiança dele é a **do sistema operacional**
(`rustls-native-certs`, carregada na subida, sem knob de
config) e a resolução s2s dele é **DNS de verdade**
(SRV por UDP pros nameservers do `/etc/resolv.conf`;
A/AAAA por `getaddrinfo`). Sem mexer em nenhuma linha
dele — SUT não se adapta à bancada, a bancada é que
encena o mundo — o harness responde nas bordas do
sistema operacional:

1. **Confiança:** o processo sobe com
   `SSL_CERT_FILE=<ca-da-bancada.pem>` no ambiente. É a
   variável que o carregador de raízes do sistema
   (`openssl-probe`, sob o `rustls-native-certs`) honra
   pra localizar a loja. Se um dia ele não honrar, a
   rodada EXTERNAL reprova e o fato vira ticket no repo
   dele — a bancada não finge que injetou âncora.
2. **Resolução:** o processo sobe num **namespace de
   montagem privado** (`unshare -m`), com dois arquivos
   de bancada bind-montados sobre os do sistema, só pra
   ele:
   - `/etc/resolv.conf` de bancada: nameserver
     `127.0.0.1` — um respondedor DNS mínimo do próprio
     driver (UDP :53, thread da instância) que responde
     consultas SRV dos domínios da coreografia a partir
     de uma tabela que a rodada registra
     (`registrar_srv`), e devolve resposta vazia pro
     resto — é o "DNS da bancada" que a SPEC-001 pede;
   - `/etc/hosts` de bancada: os domínios canônicos
     (`alfa.test`, `beta.test`) apontando pra
     `127.0.0.1`, que é por onde o `getaddrinfo` dele
     resolve o alvo do SRV.
   O namespace morre com o processo; nenhum arquivo do
   sistema é alterado, nenhuma outra frente da máquina
   enxerga a bancada. A rede continua selada: o SUT só
   alcança o loopback e as pontas da bancada.

E o caminho de volta do dialback: quando o SUT origina
dialback pro peer, o peer (como recebedor) verifica a
chave conectando no servidor autoritativo do domínio
remetente — que é o próprio SUT. Pra isso a mini-DNS da
`Rede` aprende a registrar um servidor real
(`Rede::registrar_servidor`), com os endereços que o
driver anuncia; até aqui ela só conhecia peers.

## Manifesto declarado

O que o Burburinho anuncia e a bancada cobra dele:
`mam`, `carbons`, `stream_management` e `dialback`
verdadeiros, `direct_tls` verdadeiro (ele serve as duas
portas diretas, c2s e s2s), `websocket` falso. Item não
declarado a rodada não cobra; divergência entre o
manifesto e o fio é achado.

## As rodadas do aceite (tests/burburinho.rs)

- A suíte de contrato inteira contra o driver.
- Rodada c2s: o agente validador roda a coreografia
  C1–C8 contra o Burburinho descartável (SCRAM-SHA-256,
  roster/presença sem vazamento, ida e volta, offline,
  MAM, carbons, queda e retomada SM).
- Rodada s2s: o peer roteirizado federa com o
  Burburinho nos dois sentidos — S2 por EXTERNAL com
  certificado completo, S4 por EXTERNAL com a folha
  estilo Let's Encrypt do peer (só `serverAuth`: é a
  regressão do burburinho#50 medida no servidor
  corrigido), S1 com o disco lido pela via s2s, e a
  perna de dialback com o peer de certificado não
  confiável, onde o caminho que o SUT aceitar (ou a
  recusa dele) fica registrado sem maquiagem.

Defeito do SUT que a rodada achar vira ticket nomeado
no repo `lumen/burburinho` — nunca conserto dentro
deste ticket; defeito da bancada se corrige aqui.
