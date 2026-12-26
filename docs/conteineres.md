# A bancada conteinerizada (ticket #39)

Até aqui, cada servidor da bancada era um processo do host:
o Prosody rodando da árvore extraída pra home
(`docs/prosody.md`) e o Burburinho como processo num
namespace de montagem caseiro (`docs/burburinho.md`). A
decisão da Lumen em 2026-12-26 (ticket #39): os servidores
passam a ser **contêineres descartáveis nesta VM** — não
no obizero, que é produção — com runtime, imagens e
volumes morando na home, que é o que persiste entre
restart e substituição da VM. Contêiner resolve o
isolamento total por sistema sob teste e some com o risco
de a restauração de pacotes levar o ambiente.

Isto é infraestrutura do instrumento, não régua: trilhas,
células e critérios da matriz não mudam. O aceite é uma
rodada completa com placar igual ao da rodada equivalente
pré-migração, célula a célula — célula que mudar é achado
nomeado, não ajuste silencioso. As rodadas do aceite são
`docs/sessions/2026-12-26-pre-migracao/` e
`docs/sessions/2026-12-26-pos-migracao/`: o placar é o
mesmo nas 106 células (a única divergência nomeada é a
histórica do burburinho#68, presente nas duas, porque a
rodada roda o pino antigo do Burburinho).

## Passo 0 — o runtime na home

- **Podman 4.9.3** (pacote Ubuntu 24.04,
  `4.9.3+ds1-1ubuntu0.2`), obtido pela mesma técnica do
  Prosody persistente: `apt-get install --download-only`
  da closure do pacote e `dpkg-deb -x` pra árvore em
  `~/.local/podman-4.9.3+ds1-1ubuntu0.2/`, com o marcador
  `VERSAO-PACOTE`. Nenhum pacote de sistema é instalado;
  o `dpkg` não é tocado.
- O procedimento reproduzível é
  `scripts/instalar-conteineres-persistente.sh` —
  idempotente, refaz a árvore do zero sem tocar no
  storage (imagens sobrevivem à reconstrução da árvore).
  Ele também grava a configuração do runtime sob a home:
  - `~/.config/containers/containers.conf` apontando
    `conmon`, `crun` e os binários auxiliares pra árvore
    da home;
  - `~/.config/containers/storage.conf` com `graphroot`
    e `runroot` sob `~/.local/share/containers/`
    (imagens e volumes moram aí);
  - `~/.config/containers/policy.json` aceitando as
    imagens locais da bancada (nada é puxado de registro
    nenhum: as imagens nascem aqui, por importação de
    rootfs — bancada hermética).
- O acesso do instrumento é pelo wrapper
  `~/.local/bin/podman-bancada`, que fixa o ambiente
  (configuração, storage e `XDG_RUNTIME_DIR` sob a home)
  e executa o podman da árvore. Os drivers localizam o
  runtime por esse wrapper (a variável `E2E_PODMAN_BIN`
  sobrepõe o caminho).

### O que o ambiente desta VM obrigou (medido, não presumido)

A sessão desta VM vive dentro de um namespace de usuário
do runtime da plataforma, e quatro limites dele moldaram
o desenho — cada um foi medido com um teste nomeado
antes de virar decisão:

1. **Storage `vfs`, não overlay.** A vista de
   `/home/hatch` já é ela mesma um overlay, e um upper
   de overlay não aceita ser upper de outro; montar
   FUSE também é recusado (sem `/dev/fuse` acessível).
   O `vfs` copia a rootfs por contêiner — mais lento e
   mais disco, e é o preço deste ambiente. Nada da
   medição depende do driver de storage.
2. **Sem keyring novo pro crun.** A syscall `keyctl`
   devolve EPERM pra qualquer processo aqui, e o crun
   morre tentando criar o keyring da sessão. O podman
   não repassa a opção que desliga isso; a receita
   instala um adaptador `crun-bancada` na árvore que
   insere `--no-new-keyring` nos `create`/`run`. (O
   `runc` foi testado e descartado: recusa rodar sem
   cgroups e morre em `setns`.)
3. **Sem `setns` — logo, sem `podman exec`.** Entrar em
   namespace alheio é recusado pelo ambiente (EPERM),
   inclusive pros namespaces que o próprio lado cria.
   Operação dentro da instância (registrar conta, criar
   usuário) é um **contêiner descartável irmão**, com as
   mesmas montagens: nasce, faz a escrita offline no
   diretório da instância e morre. É também por isso que
   o wrapper cria namespaces novos a cada invocação
   (mapa de identidade via `unshare --user
   --map-users=0,0,65536`): quem amarra as invocações
   entre si é o estado em arquivos sob a home, não um
   processo âncora — âncora precisaria de `setns` pra
   ser alcançada. Os intervalos de `/etc/subuid` e
   `/etc/subgid` (`root:0:65536`) são a única
   configuração fora da home, e o instalador a recria se
   faltar — o mesmo estatuto da usuária `prosody` no
   caminho antigo.
4. **`/proc` do host ligado por cima.** O `/proc` do
   ambiente tem submontagens travadas pela camada de
   fora, e montar um `proc` novo sobre elas é recusado
   pelo kernel. Todo contêiner da bancada recebe
   `-v /proc:/proc:rw`, que substitui o proc dele pelo
   do host — os servidores da bancada não leem nada de
   `/proc` que faça parte da medição.

E duas escolhas que são da bancada, não do ambiente:

- **Rede: `--network host`.** O modelo de rede da
  bancada é loopback por desenho — portas dinâmicas
  sorteadas no host, respondedor DNS próprio em
  127.0.0.1, tabelas SRV com alvo em 127.0.0.1. Bridge
  ou NAT no meio mudaria endereços que fazem parte da
  medição; o isolamento que o contêiner entrega aqui é
  o de filesystem, processo e estado — que é o que
  "descartável de verdade" cobra.
- **Sem cgroups (`--cgroups=disabled`).** O ambiente não
  delega controladores e a bancada não contabiliza
  recurso de instância; pedir cgroup aqui é pedir
  recusa.

Os argumentos comuns de todo contêiner da bancada
(`--network host --cgroups=disabled -v /proc:/proc:rw`)
moram num lugar só do código: `argumentos_base()` em
`src/conteiner.rs`, que é também a passagem única dos
drivers pro runtime — toda chamada com prazo da bancada
e pipes drenados por leitores dedicados (a lição do
ticket #21: quem decide o prazo é a bancada).

### Prova de sobrevivência

Tudo que o runtime precisa mora sob a home: árvore em
`~/.local/podman-*/`, wrapper em `~/.local/bin/`,
configuração em `~/.config/containers/`, storage em
`~/.local/share/containers/`, caches em `~/.cache/`.
`scripts/verificar-bancada-conteineres.sh` confere o
runtime de pé e um contêiner de teste respondendo a
partir só disso, sem nenhum passo de reinstalação; e a
receita de instalação foi reexecutada do zero durante o
ticket com o storage — e as imagens — intactos no fim.
Durante a execução do #39 a VM não reiniciou (o
`boot_id` conferido no início e no fim é o mesmo), então
a prova de restart é por construção e por reconstrução,
declarada assim no laudo — não por um reboot que não
aconteceu.

## Passo 1 — o Prosody como imagem

- A imagem `localhost/e2e-prosody:0.12.4-1build3` é a
  rootfs da **mesma closure de pacotes** do caminho
  antigo (o pacote pinado `prosody=0.12.4-1build3` e as
  dependências dele, do cache de `.deb` da home), mais
  o `/usr/bin/env` que o shebang dos lançadores pede.
  A versão vai como **rótulo** da imagem
  (`org.e2e.versao-pacote`), gravado dos metadados do
  próprio `.deb`, e a receita reproduzível é
  `scripts/construir-imagens-bancada.sh`.
- O driver confere o rótulo no provisionar e recusa
  versão diferente com `ERR_PROVISIONAMENTO` — o mesmo
  fail fast do marcador da árvore, mudando só onde o
  marcador mora. A existência da imagem é conferida pelo
  subcomando próprio (`image exists`): o texto do erro
  do `inspect` muda entre versões do podman e texto não
  é contrato.
- A instância é um contêiner por provisionamento:
  - o diretório da instância (config, certificados,
    dados, log) é montado no contêiner **no mesmo caminho
    absoluto** que tem no host — a configuração gerada é
    byte a byte a de antes, sem tradução de caminhos;
  - o Prosody roda em primeiro plano como processo
    principal do contêiner (`prosody --config … -F`);
  - contas nascem por contêiner descartável irmão com
    `prosodyctl register` sobre a mesma montagem (a
    escrita é offline, no diretório de dados);
  - desmontar é parar e remover o contêiner; a prova de
    desmontagem cobra contêiner ausente (conferido pelo
    runtime), portas livres e diretório removido — os
    mesmos três fatos de antes.

## Passo 2 — o Burburinho como imagem por rodada

- A imagem `localhost/e2e-burburinho:<commit>` é uma
  rootfs mínima: o binário do commit pinado (o artefato
  de hoje, construído e cacheado como hoje) mais a
  closure de bibliotecas dele, pelo `ldd` (hoje: `libc`,
  `libm`, `libgcc_s` e o carregador). Os rótulos
  `org.e2e.commit` e `org.e2e.sha256` amarram a imagem
  ao artefato; o driver garante a imagem no
  provisionamento (constrói se o pino mudou) — a imagem
  é o artefato, o contêiner é a instância.
- A instância é um contêiner por provisionamento, com o
  diretório montado no mesmo caminho absoluto (a
  configuração TOML gerada não muda), o `resolv.conf` da
  bancada montado sobre o `/etc/resolv.conf` do contêiner
  (o papel que o namespace de montagem caseiro fazia) e
  `SSL_CERT_FILE` apontando pra CA da bancada, como hoje.
- Contas nascem por contêiner descartável irmão com o
  binário da imagem, sobre o mesmo SQLite da instância
  (a trava transitória de banco segue com as tentativas
  de hoje); os logs da instância são os do runtime
  (`podman logs`), sincronizados pro arquivo da
  instância na coleta e na desmontagem; a desmontagem
  cobra os mesmos três fatos.

## Passo 3 — a fila pesada nasce conteinerizada

Só o desenho, sem execução (os tickets #7 e #8 não são
deste ciclo): ejabberd e Openfire entram direto como
imagens pela mesma receita — rootfs do artefato pinado
importada pro storage da home, imagem etiquetada pela
versão pinada, driver subindo contêiner por
provisionamento com diretório de instância montado no
mesmo caminho, operações internas por contêiner irmão.
Nenhuma extração pra home nasce pra eles.

## Aposentadoria do caminho antigo

Provada a rodada completa com placar igual, a extração
do Prosody pra home está aposentada **neste repo**: o
driver não lê mais a árvore `~/.local/prosody-*` (sem
convivência dos dois caminhos — fail fast) e
`scripts/instalar-prosody-persistente.sh` saiu do repo,
substituído pelas receitas de runtime e de imagem. A
remoção física da árvore da home fica registrada como
passo final pós-Tranche 5: a tranche em voo em outro
clone ainda usa aquela instalação, e derrubá-la no meio
não é opção.
