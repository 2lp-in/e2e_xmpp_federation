# O harness descartável do Prosody (ticket #6)

O primeiro servidor real do estágio R: o Prosody entra na
matriz como harness da própria bancada — contêiner
descartável, configurado do zero a cada provisionamento,
nunca o ATOM de produção em papel nenhum.

## O artefato pinado

- Prosody **0.12.4-1build3** (pacote Ubuntu 24.04) como
  **imagem de contêiner** no storage local do runtime da
  bancada: `localhost/e2e-prosody:0.12.4-1build3`,
  construída da mesma closure de pacotes que a antiga
  extração pra home usava — a extração foi aposentada
  no ticket #39 (ver `docs/conteineres.md`). Nada é
  instalado no sistema (`dpkg` não é tocado).
- Por quê: a restauração de pacotes desta VM removeu o
  pacote do sistema duas vezes — parando o fechamento do
  #6 e a fase 7 do #23. A imagem mora na home (storage
  do runtime em `~/.local/share/containers/`), fora do
  alcance da restauração, e sobrevive a reinício.
- O procedimento reproduzível é
  `scripts/construir-imagens-bancada.sh`: monta a rootfs
  da closure de `.deb` do cache, grava o rótulo
  `org.e2e.versao-pacote` dos metadados do próprio pacote
  e importa a imagem pro storage.
- O driver confere esse rótulo no provisionar e recusa
  versão diferente com `ERR_PROVISIONAMENTO`: a bancada
  roda o que está registrado aqui, não o que a máquina
  tiver um dia.

## O driver

`src/prosody.rs` implementa o contrato do ticket #5
(`Driver`): `ProsodyDriver::novo()` com CA própria, ou
`ProsodyDriver::da_rede(&Rede)` dividindo a CA da bancada
com o peer s2s (é o que permite a rodada s2s com EXTERNAL
de verdade: um trust anchor só pros dois lados).

`provisionar(pedido)`:

1. Cria o diretório da instância sob o temporário do
   sistema (`e2e-prosody-<pid>-<n>`): `data/`, `certs/`,
   config e log moram nele e só nele — e ele entra no
   contêiner montado no mesmo caminho.
2. Emite a folha do domínio conforme o cenário do pedido
   (CA da bancada, estilo Let's Encrypt ou autoassinada) e
   escreve certificado e chave em PEM.
3. Escreve o `prosody.cfg.lua` do zero: portas sorteadas
   (c2s STARTTLS, c2s Direct TLS, s2s STARTTLS, s2s Direct
   TLS), `data_path` e log dentro da instância, federação
   ligada com `s2s_require_encryption = true` e
   `s2s_secure_auth = true`, módulos da coreografia
   (`roster`, `saslauth`, `tls`, `dialback`, `disco`,
   `carbons`, `mam`, `smacks`, `ping`), `cafile` da bancada
   no bloco `ssl` do VirtualHost.
4. Sobe o contêiner (`prosody --config <cfg> -F`, em
   primeiro plano como processo principal dele) e espera
   as portas abrirem (senão `ERR_PORTA_NAO_ABRIU` com o
   rabo do log).

`criar_conta` roda `prosodyctl --config <cfg> register`
num contêiner descartável com a mesma montagem da
instância (a escrita é offline, no diretório de dados);
duplicar é `ERR_CONTA` (o prosodyctl recusa e o driver
traduz).

`ler_disco` entra com a conta de serviço criada no
provisionar e pergunta `disco#info`/`disco#items` ao
próprio servidor, via o agente validador (#3).

`coletar_logs` lê o arquivo de log da instância com
instante = número da linha; na desmontagem o conteúdo é
guardado em memória antes de apagar o diretório, então os
logs sobrevivem pra auditoria (item `pos-desmontagem` do
contrato).

`desmontar` para e remove o contêiner, confere os três
fatos da prova (contêiner ausente — conferido pelo
runtime, portas livres, diretório removido) e só devolve
prova completa com os três de pé.

## O que o experimento com o artefato real ensinou

- Com `authentication = "internal_hashed"` no padrão, o
  Prosody 0.12.4 anuncia só SCRAM-SHA-1 e PLAIN. A opção
  **`password_hash = "SHA-256"`** no VirtualHost troca o
  verificador guardado e o servidor passa a anunciar
  SCRAM-SHA-256 — é o que a config gerada usa, porque o
  agente validador (#3) fala SCRAM-SHA-256.
- TLS direto: o c2s existe como serviço `legacy_ssl`
  (`legacy_ssl_ports`/`legacy_ssl_ssl`); **s2s em TLS
  direto não existe no 0.12.4** (o serviço
  `s2s_direct_tls` sobe "em nenhuma porta"). Por isso o
  manifesto do Prosody declara `direct_tls = false` e o
  `enderecos` traz `s2s_direct_tls = None` — a bancada não
  declara o que o artefato não tem; a porta direta c2s é
  exposta e exercitada pela rodada mesmo assim.
- Dentro do contêiner o Prosody roda como root (a
  imagem não tem outra usuária): a config gerada segue
  declarando `run_as_root = true` (ver o próximo item) e
  a árvore da instância é montada gravável.
- Rodar como root exige **`run_as_root = true`** na
  config gerada (ticket #21): sem a opção, o `mod_posix`
  do 0.12.4 recusa root na carga do módulo e a recusa
  pode quebrar no meio do shutdown (o `prosody.shutdown`
  chama `prosody.main_thread` antes de ele existir) — a
  subida fica pela metade, sem daemonizar e sem
  pidfile, e o `prosodyctl start` não volta nunca. A
  trava é de produção; a instância de bancada é
  descartável, em loopback, numa VM selada, então a
  opção é declarada na config e o motivo mora aqui.
  Defesa complementar no driver: toda chamada ao
  runtime de contêineres tem prazo da bancada (módulo
  `conteiner`, com leitores dedicados drenando os
  pipes) — quem decide o prazo é a bancada, não a
  ferramenta.
- O fechamento do #21 (2026-12-26) provou a subida
  repetida com o conserto: 12 corridas da suíte do
  Prosody e diagnóstico isolado sem travamento nem
  falha rápida, e o teste de regressão
  `config_de_bancada_declara_run_as_root` trava a
  forma observável (config declarada + pidfile). Sem o
  conserto, o mesmo teste reproduz o defeito ao vivo:
  a subida fica presa no `prosodyctl` por tempo
  indefinido.

## Rodadas do aceite (tests/prosody.rs)

- A suíte de contrato inteira contra o driver.
- Rodada c2s: o agente validador roda a coreografia
  C1–C8 contra o Prosody descartável (SCRAM-SHA-256,
  roster, presença, offline, MAM, carbons, SM).
- Rodada s2s: o peer roteirizado federa com o Prosody
  descartável por EXTERNAL (CA compartilhada via
  `da_rede`), com o caminho registrado conferido.
- Presença com prioridade vista por uma terceira conta:
  uma observadora que assina a alice enxerga a presença
  do recurso tablet com a prioridade anunciada — é a
  asserção que discrimina o anúncio de verdade de um
  corpo trocado por `Ok(())` (o mutante que a rodada
  c2s, sozinha, não pegava: sem anunciar, o recurso
  continua fora da prioridade máxima e o carbon chega
  do mesmo jeito). A discriminação foi provada à mão:
  mutante aplicado, teste novo vermelho e rodada c2s
  verde; corpo restaurado, tudo verde.
