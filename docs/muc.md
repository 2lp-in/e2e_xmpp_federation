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
(`c2f3d02…`, a main do Burburinho com #72–#74
mergeados), aplicado pela sobreposição que o driver
já oferece (`E2E_BURBURINHO_COMMIT`) só durante o
provisionamento da trilha. O pino global do driver é
anterior ao degrau — nele as salas nem existem — e
segue valendo pras outras trilhas: cada trilha mede
a versão que o seu placar declara, e a régua antiga
não muda em silêncio.

## O estado de estreia, conferido na fonte

Em 2026-12-26: burburinho#72, #73 e #74 **fechados e
mergeados** — MUC1, MUC2 e MUC3 são medidos no fio
nesta entrega. burburinho#75–#79 **abertos**: MUC4–
MUC8 estreiam `aguardando SUT`, cada célula com o
gate nomeado no seu ticket de origem. O roteiro de
aceite do degrau (burburinho#80) segue aberto; quando
ele pousar, migra pra cá como cenário caixa-preta
pela regra vigente dos roteiros de aceite, e o placar
desta trilha vira a régua dele.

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

## Como uma linha aguardando vira medição

O ticket de origem fecha no Burburinho → o passo da
linha ganha cenário executável nesta trilha em
ticket próprio (ou no ciclo de migração do roteiro
do burburinho#80) → a rodada mede e a matriz atualiza
a célula pelo histórico, sem apagar a espera.
