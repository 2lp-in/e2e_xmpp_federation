# ADENDO-001 à SPEC-001: trilhas e matriz consolidada de resultados

Estado: vigente a partir do ticket #22 (2026-12-25).
Este adendo é parte permanente da SPEC-001. Ele define
como o instrumento organiza rodadas em **trilhas**, como
cada **função** é medida e como os resultados viram uma
**matriz consolidada** sem apagar a história.

A diretriz é a da Lumen, registrada no ticket #22: este
instrumento segue a ideia do E2E de ActivityPub — várias
trilhas, várias funções, uma matriz de resultados — e
serve também para medir XEPs e ProtoXEPs. Como no
instrumento irmão, toda medição é classificada como
cliente-servidor (**c2s**) ou servidor-servidor (**s2s**).

## 1. Definições

### 1.1 Função

Uma **função** é uma capacidade ou passo com asserção
própria, identificado por um código estável. Uma função
não é "o servidor funciona": ela nomeia uma coisa que
pode ser observada no fio ou numa interface declarada do
sistema sob teste.

As famílias iniciais são:

- `C1`–`C8`: a coreografia c2s da SPEC-001;
- `S1`–`S7`: a coreografia s2s da SPEC-001;
- os itens da suíte de contrato do driver, com os nomes
  já usados pelo runner;
- linhas novas de XEP, ProtoXEP, MUC e outras capacidades,
  criadas por ticket próprio e identificadas sem reusar
  código de outra função.

Uma linha de função registra, no mínimo:

- código e nome;
- especificação ou roteiro que define a asserção;
- transporte ou transportes em que pode ser medida;
- pré-condições e cenário;
- sistema ou componente que é o objeto da medição;
- ticket de origem, quando a linha nasce de uma frente
  externa a este repo.

Mudar a asserção de uma função é mudar a régua: exige
ticket e nova versão do cenário. Corrigir texto sem mudar
o sentido não cria versão nova.

### 1.2 Trilha

Uma **trilha** é uma combinação completa e repetível de:

- **sistema sob teste (SUT)** e sua versão ou commit;
- **contraparte** e sua versão ou commit — agente
  validador, peer roteirizado, outro SUT ou a ausência
  declarada de contraparte, quando a função é local ao
  driver;
- **transporte**: `c2s` ou `s2s`;
- **direção**, quando ela muda o sentido da medição;
- **estágio**: `P` (protocolo, contra ponta de
  referência) ou `R` (real, entre implementações);
- conjunto de funções e versão dos cenários;
- cenário de certificado e de rede, quando relevantes.

O nome público da trilha deve permitir distinguir esses
elementos sem abrir o pacote da rodada. A forma geral é:

```text
<transporte>:<sut>×<contraparte>[:<variante>]
```

Exemplos de forma, não uma lista fechada:

- `c2s:burburinho×agente`
- `c2s:prosody×agente`
- `s2s:burburinho→prosody`
- `s2s:prosody→burburinho`
- `s2s:burburinho×peer`
- `contrato:falso`

Ida e volta em federação são trilhas distintas quando a
asserção é direcional. Escrever `s2s:a×b` só é aceitável
quando o cenário declara expressamente que executou e
registrou os dois sentidos, com célula própria para
cada sentido na evidência.

### 1.3 Rodada

Uma **rodada** é uma execução datada de uma ou mais
trilhas. A rodada produz o pacote de auditoria já
definido pela SPEC-001 em `docs/sessions/<data>-<id>/`.
A matriz consolidada resume rodadas; ela nunca substitui
o pacote que prova cada resultado.

## 2. A matriz consolidada

A visão consolidada canônica vive em
`docs/matriz-consolidada.md`, criada e mantida pelo
runner no ticket #23. Este adendo define o formato; a
implementação não pode inventar outro.

A matriz tem duas camadas:

1. **Visão atual** — para cada par função × trilha, o
   resultado mais recente, com data e ponteiro para o
   pacote da rodada que o produziu.
2. **Histórico** — uma linha acrescentada por resultado
   de rodada, em ordem cronológica, sem reescrever,
   apagar ou "corrigir" linhas antigas. Se uma leitura
   antiga estiver errada, a correção é uma rodada nova
   ou uma nota datada que aponta para a evidência; o
   placar antigo permanece legível.

Os pacotes em `docs/sessions/` são imutáveis depois de
publicados no repo. Uma rodada nova cria um pacote novo
e acrescenta linhas ao histórico. A visão atual pode
passar a apontar para a rodada mais recente, porque ela
é um índice da última medição — não é uma reescrita do
placar anterior, que continua no histórico e no pacote.

### 2.1 Forma da visão atual

As linhas são funções; as colunas são trilhas. Cada
célula contém:

- o estado (seção 3);
- a data da medição;
- o link ou caminho do pacote da rodada;
- o ticket, quando o estado for divergência nomeada,
  ausência de implementação ou espera por um SUT.

Exemplo ilustrativo:

| Função | `c2s:burburinho×agente` | `c2s:prosody×agente` |
|---|---|---|
| C7 — carbons | divergência nomeada (burburinho#68) · 2026-12-25 · `docs/sessions/2026-12-25-inaugural/` | passa · 2026-12-25 · `docs/sessions/2026-12-25-inaugural/` |

Texto livre não substitui o estado. Detalhes, stanzas,
logs e explicação ficam no pacote da rodada e no bloco
de evidências da trilha.

### 2.2 Identidade de uma célula

A chave de uma célula é:

```text
função + SUT/versão + contraparte/versão + transporte +
direção + estágio + versão do cenário + variante relevante
```

Se qualquer elemento dessa chave muda de modo a poder
mudar o resultado, a consolidação não deve fingir que é
a mesma medição. A visão atual pode agrupar por trilha
pública, mas o histórico guarda a chave completa.

Versão de SUT desconhecida não vira "atual": registra-se
`versão não declarada` e a rodada é tratada como
evidência limitada, com a limitação nomeada.

## 3. Estados de uma célula

Os estados são fechados. Estado novo exige emenda desta
spec por ticket próprio.

| Estado | Significado | Para a rodada? |
|---|---|---|
| `passa` | A asserção foi executada e satisfeita. | Não |
| `falha` | A asserção foi executada e não satisfeita, sem divergência previamente nomeada que explique o resultado. | Sim: é o primeiro vermelho da rodada |
| `divergência nomeada` | O comportamento medido diverge da régua e já tem ticket no repo dono do defeito ou da decisão. A célula aponta para esse ticket. | Não, se a guarda confirmar exatamente a divergência registrada |
| `não suportado (declarado)` | O SUT ou o driver declara, antes da medição, que não oferece a capacidade. A declaração é a evidência. | Não |
| `sem implementação` | A especificação ou roteiro existe, mas a capacidade ainda não foi implementada no SUT. Não é uma falha de protocolo medida no fio; é um censo, com a fonte da ausência nomeada. | Não |
| `aguardando SUT` | A linha depende de uma entrega externa ainda não pousada — por exemplo, um degrau ou ticket do SUT. O cenário pode estar desenhado, mas não foi executado porque a pré-condição objetiva não existe. | Não |
| `não se aplica` | A função não pertence estruturalmente àquela trilha — por exemplo, uma função s2s numa trilha c2s. Não é ausência nem suporte negado. | Não |
| `não executado` | A função pertencia à rodada, mas a execução parou antes dela ou a rodada foi interrompida. O motivo fica no pacote. | Não é resultado de medição |

### 3.1 Distinções que não podem ser borradas

- **Falha não é divergência.** Só vira divergência
  nomeada depois de medida, diagnosticada e ticketada
  no repo dono. Antes disso, a rodada é vermelha.
- **Divergência não é passe.** A guarda de uma
  divergência confirma que o comportamento continua
  exatamente o divergido e ticketado. Se ele mudar em
  qualquer direção — piorar, melhorar ou passar — a
  célula muda e o fato é registrado; a guarda quebra
  para chamar atenção, não para esconder a mudança.
- **Sem implementação não é falha inventada.** Se não
  há implementação para colocar no fio, não se força
  um cenário até ele "falhar". Registra-se o censo e a
  fonte: ticket, manifesto, anúncio disco ou documento
  do SUT.
- **Aguardando SUT não é sem implementação.** O primeiro
  estado aponta uma entrega futura nomeada; o segundo
  registra que, na versão medida, a capacidade não
  existe. Quando a entrega pousa, uma rodada nova mede
  e a célula sai de `aguardando SUT` pelo histórico.
- **Não suportado exige declaração.** Silêncio, timeout
  ou ausência de resposta não são declaração de não
  suporte; são evidência a diagnosticar.
- **Não executado não é neutro.** Ele preserva a
  diferença entre "medimos e este é o estado" e "não
  chegamos a medir".

## 4. Como uma rodada entra na matriz

1. O runner executa as trilhas pedidas e gera primeiro
   o pacote da rodada, com `placar.md`, `transcript.md`
   e `artifacts/`.
2. Cada célula do placar traz função, trilha, estado,
   evidência curta e ponteiro para artefato quando o
   estado não for `passa`.
3. A consolidação lê pacotes publicados, nunca memória
   de execução nem arquivo temporário. Rodada sem pacote
   não entra na matriz.
4. Para cada célula executada, uma linha é acrescentada
   ao histórico com data, rodada, chave completa da
   célula, estado e ticket associado, quando houver.
5. A visão atual passa a apontar, para aquela chave,
   para a medição mais recente. As linhas anteriores do
   histórico e os pacotes antigos não mudam.
6. Se a mesma rodada for importada duas vezes, a
   consolidação reconhece o mesmo pacote e não duplica
   o histórico.
7. Divergência sem ticket no repo dono não pode ser
   consolidada como `divergência nomeada`; ela permanece
   `falha` até o ticket existir.

A rodada inaugural do ticket #11 é a semente histórica
da matriz: o pacote
`docs/sessions/2026-12-25-inaugural/` entra sem ser
reescrito quando o ticket #23 implementar a consolidação.

## 5. Linhas de XEP e ProtoXEP

Uma XEP ou ProtoXEP entra na matriz como uma ou mais
funções, nunca como uma linha genérica "suporta a XEP".
Cada função corresponde a uma asserção observável do
protocolo proposto.

O cadastro de uma linha registra:

- nome e identificador da XEP ou ProtoXEP;
- versão, rascunho ou commit da especificação medida;
- tickets de origem e de implementação;
- SUT e contraparte;
- se a leitura é c2s, s2s ou ambas;
- para federação, os dois sentidos como medições
  separadas;
- estado de implementação conhecido antes da rodada.

Se a implementação ainda não existe no SUT, a célula é
`sem implementação` ou `aguardando SUT`, conforme a
seção 3. Não se cria cenário impossível só para produzir
um vermelho. Se a implementação existe, o cenário roda
contra servidor descartável e o resultado é medido como
qualquer outra função.

Uma ProtoXEP da Tulipa ou de colaboradora externa é
medida pelo texto dela, não pela intenção atribuída a
ela. Divergência entre texto, implementação e fio é
achado nomeado na frente dona correspondente.

## 6. Linhas de MUC

As funções de sala entram como família própria, sem
ocupar códigos `C` ou `S` da coreografia básica. Os
códigos permanentes são:

| Código | Função de sala |
|---|---|
| `MUC1` | Fundação e descoberta de sala |
| `MUC2` | Entrar/sair e presença de ocupante |
| `MUC3` | Persistência e configuração de sala |
| `MUC4` | Mensagem de grupo |
| `MUC5` | Moderação |
| `MUC6` | Convites |
| `MUC7` | Arquivo de sala (MAM de sala) |
| `MUC8` | Identidade estável de ocupante |

A leitura primária de MUC é c2s. Leitura s2s só entra
quando a função tiver sentido federado ou multidomain
no SUT. Federação de salas entre servidores distintos
não é pré-condição deste adendo nem pode ser inferida
de uma célula c2s. Quando o SUT promete apenas domínios
irmãos no mesmo servidor, a trilha nomeia esse cenário
como multidomain e não como federação entre servidores.

Os cenários e a régua histórica da família MUC são os
do ticket #27, derivados do roteiro de aceite do degrau
4 do Burburinho (burburinho#80), sem apagar o placar
daquele roteiro.

## 7. Evidência mínima por estado

- `passa`: a asserção e a observação que a satisfez;
- `falha`: a asserção, a observação contrária e o
  artefato que permite reproduzir;
- `divergência nomeada`: o comportamento esperado, o
  comportamento medido e o ticket no repo dono;
- `não suportado (declarado)`: a declaração do SUT ou
  do manifesto do driver;
- `sem implementação`: a fonte que permite afirmar a
  ausência naquela versão;
- `aguardando SUT`: o ticket ou entrega externa e a
  pré-condição objetiva que falta;
- `não se aplica`: a razão estrutural;
- `não executado`: o ponto de parada da rodada.

Sem evidência mínima, a célula não está pronta para a
matriz consolidada.

## 8. Contagens e leitura pública

Toda apresentação da matriz informa o denominador:
quantas funções, quantas trilhas e quantas células por
estado. "Tudo verde" só pode significar células medidas
com estado `passa`; divergências, ausências, esperas e
não execuções são contadas separadamente e continuam
visíveis.

A leitura recomendada é sempre nesta ordem:

1. falhas novas;
2. divergências nomeadas e seus tickets;
3. células `sem implementação` e `aguardando SUT`, com
   o que falta para medir;
4. passes e a rodada que os prova.

## 9. Decisões recusadas

- **Um placar solto por rodada, sem consolidação:**
  obrigaria a reler todos os pacotes para saber o estado
  atual e perderia regressões entre rodadas. Recusado.
- **Reescrever o placar antigo quando o resultado muda:**
  destruiria a régua histórica. Recusado; a história é
  acrescentada, nunca editada retroativamente.
- **Tratar ausência de implementação como falha:**
  misturaria censo de cobertura com defeito de
  protocolo e produziria vermelho sem medição. Recusado.
- **Uma célula genérica por XEP:** esconderia qual
  asserção passou e qual não foi implementada. Recusado;
  XEP entra por funções observáveis.
- **Ida e volta federadas numa célula só:** uma direção
  verde esconderia a outra vermelha. Recusado.

## 10. Relação com os tickets

- O ticket #23 implementa este formato no runner.
- O ticket #24 cadastra e mede as trilhas de XEPs e
  ProtoXEPs.
- O ticket #27 cadastra e mede a família MUC.
- Tickets futuros de SUT, cliente, bouncer ou XEP usam
  esta chave de trilha e estes estados; formato novo é
  emenda da spec, não convenção local de um ticket.

## 11. Aceite do #22

Este adendo cobre os quatro pontos do escopo do ticket:
define os eixos e a chave completa da trilha; define a
matriz em visão atual e histórico, sem reescrever
placares ou pacotes antigos; liga a consolidação ao
pacote de auditoria de cada rodada; e define como XEPs,
ProtoXEPs e a família MUC viram linhas de função e
trilhas próprias. A implementação da consolidação é o
ticket #23, não este adendo.
