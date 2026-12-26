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
nomeado, não ajuste silencioso.

## Passo 0 — o runtime na home

- **Podman 4.9.3** (pacote Ubuntu 24.04,
  `4.9.3+ds1-1ubuntu0.2`), obtido pela mesma técnica do
  Prosody persistente: `apt-get install --download-only`
  da closure do pacote e `dpkg-deb -x` pra árvore em
  `~/.local/podman-<versão>/`. Nenhum pacote de sistema é
  instalado; o `dpkg` não é tocado.
- O procedimento reproduzível é
  `scripts/instalar-conteineres-persistente.sh` —
  idempotente, refaz a árvore do zero. Ele também grava
  a configuração do runtime sob a home:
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
- **Namespace de usuário:** os contêineres sobem com
  `--userns=auto`; os intervalos de subuid/subgid do
  usuário da sessão são registrados pelo instalador de
  forma reproduzível (é a única configuração fora da
  home, e o instalador a recria se faltar — o mesmo
  estatuto da usuária `prosody` no caminho antigo). Se o
  ambiente recusar o namespace, a recusa é erro nomeado
  do provisionamento, não fallback silencioso.
- **Rede: `--network host`.** O modelo de rede da
  bancada é loopback por desenho — portas dinâmicas
  sorteadas no host, respondedor DNS próprio em
  127.0.0.1, tabelas SRV com alvo em 127.0.0.1 e o
  `local-data` do Prosody apontando pra 127.0.0.1. Bridge
  ou NAT no meio mudaria endereços que fazem parte da
  medição; o isolamento que o contêiner entrega aqui é o
  de filesystem, processo e estado — que é o que
  "descartável de verdade" cobra. Cada contêiner nasce
  com a rodada e morre com ela, com estado zero entre
  rodadas.
- **Prova de restart:** `scripts/verificar-bancada-conteineres.sh`
  confere o runtime de pé e um contêiner de teste
  funcionando a partir só da home, sem nenhum passo de
  reinstalação. É a prova do passo 0 repetida no fim do
  ticket.

## Passo 1 — o Prosody como imagem

- A imagem `localhost/e2e-prosody:0.12.4-1build3` é a
  rootfs da **mesma closure de pacotes** do caminho
  antigo (o pacote pinado `prosody=0.12.4-1build3` e as
  dependências dele), importada pro storage local. O
  marcador `VERSAO-PACOTE` vai dentro da imagem, gravado
  dos metadados do próprio `.deb`, e a receita reproduzível
  é `scripts/construir-imagens-bancada.sh`.
- O driver confere a versão da imagem no provisionar e
  recusa versão diferente com `ERR_PROVISIONAMENTO` — o
  mesmo fail fast do marcador da árvore, mudando só onde
  o marcador mora.
- A instância é um contêiner por provisionamento:
  - o diretório da instância (config, certificados,
    dados, log) é montado no contêiner **no mesmo caminho
    absoluto** que tem no host — a configuração gerada é
    byte a byte a de hoje, sem tradução de caminhos;
  - o Prosody roda em primeiro plano como processo
    principal do contêiner (`prosody --config … -F`);
  - contas nascem por `podman exec … prosodyctl register`,
    com o mesmo prazo e a mesma disciplina de espera do
    `ctl()` de hoje (a lição do ticket #21: quem decide o
    prazo é a bancada);
  - desmontar é parar e remover o contêiner; a prova de
    desmontagem cobra contêiner ausente, portas livres e
    diretório removido — os mesmos três fatos de hoje.

## Passo 2 — o Burburinho como imagem por rodada

- A imagem `localhost/e2e-burburinho:<commit>` é uma
  rootfs mínima: o binário do commit pinado (o artefato
  de hoje, construído e cacheado como hoje) mais a
  closure de bibliotecas dele (`libc`, `libm`,
  `libgcc_s` e o carregador, pelo `ldd`). O driver
  (re)constrói a imagem quando o pino muda; a imagem é
  o artefato, o contêiner é a instância.
- A instância é um contêiner por provisionamento, com o
  diretório montado no mesmo caminho absoluto (a
  configuração TOML gerada não muda), o `resolv.conf` da
  bancada montado sobre o `/etc/resolv.conf` do contêiner
  (o papel que o namespace de montagem caseiro fazia) e
  `SSL_CERT_FILE` apontando pra CA da bancada, como hoje.
- Contas nascem por `podman exec` com o binário da
  imagem, sobre o mesmo SQLite da instância; a
  desmontagem cobra os mesmos três fatos.

## Passo 3 — a fila pesada nasce conteinerizada

Só o desenho, sem execução (os tickets #7 e #8 não são
deste ciclo): ejabberd e Openfire entram direto como
imagens pela mesma receita — rootfs do artefato pinado
importada pro storage da home, imagem etiquetada pela
versão pinada, driver subindo contêiner por
provisionamento com diretório de instância montado no
mesmo caminho. Nenhuma extração pra home nasce pra eles.

## Aposentadoria do caminho antigo

Provada a rodada completa com placar igual, a extração
do Prosody pra home é aposentada **neste repo**: o driver
deixa de ler a árvore `~/.local/prosody-*` (sem
convivência dos dois caminhos — fail fast) e
`scripts/instalar-prosody-persistente.sh` é substituído
pela receita de imagem. A remoção física da árvore da
home fica registrada como passo final pós-Tranche 5: a
tranche em voo em outro clone ainda usa aquela
instalação, e derrubá-la no meio não é opção.
