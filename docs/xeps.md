# As trilhas de ProtoXEPs e XEPs na matriz (ticket #24)

O instrumento mede XEPs e ProtoXEPs como mede o resto:
por **funções observáveis**, nunca por uma célula
genérica de "suporta a XEP" (ADENDO-001, seção 5). Este
documento é o cadastro permanente das linhas de função
da primeira leva — as ProtoXEPs da Isa — e da rodada de
censo que as estreia na matriz.

## A primeira leva

Do lado do servidor, as ProtoXEPs ticketadas no
Burburinho (`lumen/burburinho`):

| Código | Função observável | Origem |
|---|---|---|
| `CL1` | Canais leves: habilitar o canal por sessão | burburinho#43 |
| `CL2` | Canais leves: retenção com CSI | burburinho#43 |
| `CL3` | Canais leves: entrega adiada (`<deferred/>`) | burburinho#43 |
| `FV1` | Fediverse: vínculo — start, authorize, finish | burburinho#44 |
| `FV2` | Fediverse: vínculo — discoverable | burburinho#44 |
| `FV3` | Fediverse: vínculo — unlink | burburinho#44 |
| `FV4` | Fediverse: directory | burburinho#45 |
| `FV5` | Fediverse: ask | burburinho#45 |
| `FV6` | Fediverse: inbox, confirm e `<changed/>` | burburinho#45 |
| `CI1` | Círculos: leitura | burburinho#46 |
| `CI2` | Círculos: criação e convite | burburinho#46 |
| `CI3` | Círculos: sala e roster | burburinho#46 |
| `CI4` | Círculos: papéis | burburinho#47 |
| `CI5` | Círculos: transferência de dono | burburinho#47 |
| `CI6` | Círculos: remoção | burburinho#47 |
| `CI7` | Círculos: escopos de saída | burburinho#47 |
| `SV1` | Supervisionadas: guardian e comandos | burburinho#48 |
| `SV2` | Supervisionadas: enforcement | burburinho#48 |
| `SC1` | Agendadas: agendar e entregar na hora marcada | burburinho#49 |

Do lado do cliente, as mesmas famílias no Cochicho
(`lumen/lauda`): `CL1`–`CL3` de lauda#283, `FV1`–`FV6`
de lauda#284, `CI1`–`CI7` de lauda#285, `SV1`–`SV2` de
lauda#286 e `SC1` de lauda#287. Os códigos são os mesmos
porque a asserção é a mesma; quem muda é a trilha — e a
chave da célula inclui a trilha (ADENDO-001, seção 2.2).

O namespace conhecido da leva é o dos canais leves,
`urn:xmpp:isacloud:muc-light:0`, citado no desenho do
próprio Burburinho. Os demais namespaces vivem nos
rascunhos das ProtoXEPs e entram neste cadastro quando
a implementação os anunciar — namespace não se inventa
em censo.

## As trilhas do censo

- `c2s:burburinho-protoxeps` — as 19 linhas do servidor,
  via c2s (é a leitura que as ProtoXEPs pedem: cliente
  contra o próprio servidor). Leitura s2s destas linhas
  nasce quando houver implementação com sentido
  federado para medir; o censo não a fabrica.
- `c2s:cochicho-protoxeps` — as 19 linhas do cliente,
  via c2s, contra o Burburinho descartável quando o
  harness do Cochicho existir.

## O estado de estreia: censo, não medição

No censo de 2026-12-26, conferido na fonte:

- os 12 tickets de origem (burburinho#43–#49 e
  lauda#283–#287) estão **abertos, só ticketados** —
  nenhum comentário, nenhum laudo;
- nenhum namespace `urn:xmpp:isacloud:*` aparece no
  código do Burburinho nem no do Lauda (só nos
  documentos de desenho e levantamento de paridade).

Então as células estreiam como o ADENDO-001 manda:

- **servidor: `sem implementação`** — a especificação
  existe (o ticket de origem), a capacidade não está na
  versão medida, e a fonte da ausência é nomeada na
  célula (o ticket e a conferência de código acima);
- **cliente: `aguardando SUT`** — além da implementação
  faltar no Lauda, o próprio harness do Cochicho como
  cliente sob teste ainda não existe neste instrumento:
  é o ticket **#12**, o gate nomeado de cada célula.

Nenhuma célula de censo é `falha`: falha é asserção
executada e não satisfeita, e aqui não há o que executar
no fio. Quando uma implementação pousar, a linha ganha
cenário executável em ticket próprio, e a célula muda
pelo histórico — o censo fica como a régua de partida.

## Como uma linha sai do censo

1. O ticket de origem fecha na frente dona (Burburinho
   ou Lauda) com a capacidade no fio.
2. Um ticket novo neste repo desenha o cenário da linha
   (ou da família) contra servidor descartável, com a
   asserção observável do cadastro acima.
3. A rodada mede e publica o pacote; a matriz atualiza
   a célula pelo histórico, sem apagar o censo.
