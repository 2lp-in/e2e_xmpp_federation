# O harness descartável do Prosody (ticket #6)

O primeiro servidor real do estágio R: o Prosody entra na
matriz como harness da própria bancada — processo
descartável, configurado do zero a cada provisionamento,
nunca o ATOM de produção em papel nenhum.

## O artefato pinado

- Prosody **0.12.4-1build3** (pacote Ubuntu 24.04), binário
  `/usr/bin/prosody`, controle `/usr/bin/prosodyctl`.
- O driver confere o pacote instalado (`dpkg-query`) no
  provisionar e recusa versão diferente com
  `ERR_PROVISIONAMENTO`: a bancada roda o que está
  registrado aqui, não o que a máquina tiver um dia.

## O driver

`src/prosody.rs` implementa o contrato do ticket #5
(`Driver`): `ProsodyDriver::novo()` com CA própria, ou
`ProsodyDriver::da_rede(&Rede)` dividindo a CA da bancada
com o peer s2s (é o que permite a rodada s2s com EXTERNAL
de verdade: um trust anchor só pros dois lados).

`provisionar(pedido)`:

1. Cria o diretório da instância sob o temporário do
   sistema (`e2e-prosody-<pid>-<n>`): `data/`, `certs/`,
   config, log e pidfile moram nele e só nele.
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
4. Sobe o processo e espera as quatro portas abrirem
   (senão `ERR_PORTA_NAO_ABRIU` com o rabo do log).

`criar_conta` usa `prosodyctl --config <cfg> register`
com o ambiente apontado pra instância; duplicar é
`ERR_CONTA` (o prosodyctl recusa e o driver traduz).

`ler_disco` entra com a conta de serviço criada no
provisionar e pergunta `disco#info`/`disco#items` ao
próprio servidor, via o agente validador (#3).

`coletar_logs` lê o arquivo de log da instância com
instante = número da linha; na desmontagem o conteúdo é
guardado em memória antes de apagar o diretório, então os
logs sobrevivem pra auditoria (item `pos-desmontagem` do
contrato).

`desmontar` mata o processo pelo pidfile, confere os três
fatos da prova (processo ausente, portas livres,
diretório removido) e só devolve prova completa com os
três de pé.

## Rodadas do aceite (tests/prosody.rs)

- A suíte de contrato inteira contra o driver.
- Rodada c2s: o agente validador roda a coreografia
  C1–C8 contra o Prosody descartável (SCRAM-SHA-256,
  roster, presença, offline, MAM, carbons, SM).
- Rodada s2s: o peer roteirizado federa com o Prosody
  descartável por EXTERNAL (CA compartilhada via
  `da_rede`), com o caminho registrado conferido.
