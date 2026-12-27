# A trilha MUC na matriz (ticket #27)

As salas (MUC, XEP-0045) entram na matriz como
trilha própria, nos moldes do ADENDO-001: linhas de
função observáveis, medidas contra o Burburinho
descartável como sistema sob teste — nunca contra
servidor real. As funções são as do degrau 4 do
Burburinho (burburinho#72–#79); a medição é aqui.

## As linhas

| Código | Função observável | Origem |
|---|---|---|
| `MUC1` | Fundação e descoberta: o serviço de salas se anuncia no domínio e responde por si | burburinho#72 |
| `MUC2` | Entrar, sair e presença de ocupante: quem está dentro é visível | burburinho#73 |
| `MUC3` | Persistência e configuração: sala persistente sobrevive a todos saírem e aceita o formulário do dono | burburinho#74 |
| `MUC4` | Mensagem de grupo: groupchat chega a todos os ocupantes, com reflexão e histórico ao entrar | burburinho#75 |
| `MUC5` | Moderação: papéis e ações de moderação da sala | burburinho#76 |
| `MUC6` | Convites: direto e mediado, conforme o degrau entregar | burburinho#77 |
| `MUC7` | Arquivo de sala: o histórico é recuperável pelo MAM de sala | burburinho#78 |
| `MUC8` | Identidade estável de ocupante entre sessões | burburinho#79 |

A trilha é `c2s:burburinho-muc`. O serviço de salas
do SUT é `conference.<domínio>` — endereço que o
próprio burburinho#72 fixou.

A versão do SUT desta trilha é o commit do degrau 4
completo (`f9d22e2f30cd98affda679b48dea41b2ef3e093d`,
a main do Burburinho com #72–#79 mergeados e o
aceite #80 fechado), aplicado pela sobreposição que
o driver já oferece (`E2E_BURBURINHO_COMMIT`) só
durante o provisionamento da trilha. O pino global
do driver é anterior ao degrau — nele as salas nem
existem — e segue valendo pras outras trilhas: cada
trilha mede a versão que o seu placar declara, e a
régua antiga não muda em silêncio.

## O estado atual (2026-12-27, ticket #56)

As oito linhas são medidas no fio: MUC1–MUC8 em
`passa` na rodada `2026-12-27-muc-degrau4` (pacote
em `docs/sessions/`), contra o commit do degrau 4
completo declarado acima. Nenhuma divergência foi
medida nesta rodada — nenhum ticket nasceu no repo
do Burburinho por causa dela.

## O estado de estreia, conferido na fonte (registro histórico)

Em 2026-12-26: burburinho#72, #73 e #74 **fechados e
mergeados** — MUC1, MUC2 e MUC3 são medidos no fio
nesta entrega. burburinho#75–#79 **abertos**: MUC4–
MUC8 estreiam `aguardando SUT`, cada célula com o
gate nomeado no seu ticket de origem. O roteiro de
aceite do degrau (burburinho#80) segue aberto; quando
ele pousar, migra pra cá como cenário caixa-preta
pela regra vigente dos roteiros de aceite, e o placar
desta trilha vira a régua dele. *(Registro da
estreia, mantido como histórico: o degrau pousou, o
aceite #80 fechou e a migração aconteceu no ticket
#56 — o estado vigente é o da seção anterior.)*

## A leitura s2s de MUC — desenho, não medição

Federação de salas ficou fora do degrau 4. A leitura
s2s que o ticket #27 admite é a multidomain do mesmo
servidor (dois domínios, dois serviços de sala, um
SUT) — e o harness deste instrumento provisiona um
domínio por instância de SUT, então essa leitura
**não é executada neste ciclo**: fica desenhada aqui
e nasce em ticket próprio quando houver harness
multidomain. Nenhuma célula s2s de MUC é fabricada
sem esse chão.

## A medição de MUC4–MUC8 (ticket #56)

O degrau 4 pousou inteiro no Burburinho: #75–#79
mergeados e o aceite dele (#80, nove cenários em
`docs/aceite-muc.md` do repo dele) fechado na main
`f9d22e2f30cd98affda679b48dea41b2ef3e093d`. Este
ciclo mede as cinco linhas que estrearam aguardando,
calibradas por aquele roteiro — cenário caixa-preta
próprio por linha, sem copiar a suíte interna dele:

- **MUC4** (cenário 3 dele, `conversa-de-grupo`):
  alice e bob ocupam a sala; a fala de grupo da alice
  reflete pros dois com `from` = `sala/alice`; o bob
  sai, a alice fala de novo, o bob volta e recebe o
  histórico ao entrar — as falas em ordem, cada uma
  com `<delay>` do instante original.
- **MUC5** (cenário 4, `moderacao-afiliacoes-e-papeis`):
  na sala só de membros, o bob sem vínculo é recusado
  (`registration-required`); concedido `member` pelo
  `muc#admin`, ele entra como membro; a participante
  sem privilégio que tenta expulsar recebe
  `forbidden`; a dona expulsa o bob pelo `muc#admin`
  (papel `none` por nick) e ele recebe a saída com o
  código `307` — e volta a entrar, porque kick não é
  ban.
- **MUC6** (cenário 5, `convites-mediado-direto-e-recusa`):
  o convite mediado chega ao bob como mensagem da
  sala nomeando quem convidou; a recusa dele volta à
  alice pela sala nomeando quem recusou; convidado de
  novo pra sala só de membros, o convite mediado
  destrava a entrada dele como membro; o convite
  direto chega pelo 1:1 com o `<x
  xmlns='jabber:x:conference'>` intacto.
- **MUC7** (cenário 6, `arquivo-da-sala-mam`): as
  falas de grupo da sala são consultadas pelo MAM
  endereçado à sala — a ocupante recebe os
  `<result>` em ordem com `<forwarded>`/`<delay>` e
  o `<fin>` com a contagem; quem saiu da sala recebe
  `forbidden` sem conteúdo.
- **MUC8** (cenário 7, `occupant-id-estavel-e-opaco`):
  o `<occupant-id>` da presença da alice é igual ao
  da reflexão da fala dela, difere do do bob e do
  dela noutra sala, e se repete quando ela volta com
  outro recurso e outro nick — estável por (sala,
  conta), opaco (64 hex, sem JID legível).

Os métodos novos do agente validador entram no
padrão dos existentes: fala de grupo e espera de
reflexão/histórico, entrada com erro esperado,
configuração genérica pelo formulário do dono, atos
do `muc#admin`, convites mediado/direto e recusa,
consulta MAM endereçada à sala e leitura do
`occupant-id` de uma stanza. Divergência medida no
Burburinho vira ticket no repo dele; aqui a célula
vira divergência nomeada apontando pra ele — nunca
conserto neste repo nem célula forçada.

## Mutação do diff (ciclo #56, fase 7)

Campanha com `cargo-mutants` à mão sobre o diff
contra a `main` (`--in-diff`, testes `--lib --test
muc`, `TMPDIR` em disco de RAM), em três rodadas —
a primeira interrompida pelo ambiente aos 53
mutantes e retomada por fatias até cobrir o diff
inteiro: **110 mutantes — 86 mortos, 20 escapados
nomeados abaixo, 4 inviáveis**. Os inviáveis:
`Default::default()` pra `TrilhaResultado` e pra
`ArquivoMam` (nenhum dos dois implementa `Default`,
E0277) e a troca `+`→`*` no cálculo do prazo do MAM
de sala, que não compila no contexto.

Os 20 escapados, um a um:

- **Afrouxamento `&&`→`||` (e um `==`→`!=`) nos
  predicados de espera do agente** (16: em
  `esperar_grupo` ×3, `esperar_historico` ×2,
  `administrar` ×1, `esperar_convite_mediado` ×1,
  `esperar_convite_direto` ×2,
  `consultar_arquivo_sala` ×3 — dois de conjunção e
  o `>`→`>=` do prazo —, e `entrar_sala_com_senha`
  ×4): nos fluxos medidos
  nenhuma stanza concorrente casa parcialmente com
  o predicado (remetente ou corpo isolados), e quem
  chama reconfere o conteúdo devolvido — remetente,
  corpo, `<delay>`, código de moderação — antes de
  dar a célula por passada. Um 17º mutante desta
  classe (`esperar_convite_mediado`, linha do
  `from`) escapou na primeira rodada e **morreu**
  na terceira: fronteira de tempo, não de lógica.
- **Guardas compostas `||`→`&&` em `muc.rs`** (4:
  a conferência do histórico ao entrar e três
  ramos da conferência do arquivo da sala): as
  guardas só são exercidas no caminho de sucesso —
  não há fluxo negativo que injete histórico ou
  arquivo errado pra elas morderem.
- A campanha expôs um método sem cenário:
  `entrar_sala_com_senha` nasceu na spec e nenhum
  cenário o usou (a entrada com senha ficou fora
  do recorte medido). Ele **saiu** nesta fase —
  superfície sem exercício não fica.

## Como uma linha aguardando vira medição

O ticket de origem fecha no Burburinho → o passo da
linha ganha cenário executável nesta trilha em
ticket próprio (ou no ciclo de migração do roteiro
do burburinho#80) → a rodada mede e a matriz atualiza
a célula pelo histórico, sem apagar a espera.
