# Contrato de driver: desenho de implementação

Documento permanente do ticket #5. A norma do contrato é
a SPEC-001 (seção "Contrato de driver"); este documento
registra **como** o contrato se materializa em Rust neste
repo — tipos, erros e os itens da suíte de contrato. Se
os dois divergirem, vale a SPEC-001 e este documento é
corrigido.

## Onde mora

- `src/driver.rs` — os tipos do contrato e a trait
  `Driver`.
- `src/falso.rs` — o `DriverFalso`, implementação de
  referência em memória.
- `src/contrato.rs` — a suíte de contrato como função:
  `executar_suite(&mut dyn Driver) -> RelatorioSuite`.
- `tests/contrato.rs` — a suíte rodada contra o driver
  falso (tem que passar inteira) e contra um driver
  propositalmente quebrado (tem que falhar no item
  certo).

## Tipos do contrato

- `Pedido` — o que o runner pede ao provisionar:
  domínio (sob `.test`), cenário de certificado
  (`CenarioCertificado`: `CaBancada`, `EstiloLetsEncrypt`,
  `Autoassinado`) e o manifesto de capacidades esperado.
- `Capacidades` — o manifesto declarado do SUT: `mam`,
  `carbons`, `stream_management`, `dialback`,
  `websocket`, `direct_tls`. Item não declarado é item
  que a rodada não cobra.
- `Enderecos` — host e portas como a bancada alcança a
  instância na rede selada: c2s STARTTLS, c2s Direct
  TLS, s2s STARTTLS, s2s Direct TLS (porta ausente =
  `None`, nunca zero disfarçado).
- `AnuncioDisco` — o anúncio cru lido do SUT: XML do
  `disco#info` e do `disco#items`, sem interpretação.
- `LinhaLog` — uma linha de log com instante lógico da
  instância (contador monotônico desde o provisionar),
  pra ordenação ser determinística sem depender de
  relógio.
- `ProvaDesmontagem` — o resultado da desmontagem:
  processo ausente, portas livres, diretório removido,
  cada um como fato conferido, não como promessa.

## A trait

```rust
pub trait Driver {
    fn provisionar(&mut self, pedido: &Pedido) -> Result<(), ErroDriver>;
    fn criar_conta(&mut self, usuario: &str, senha: &str) -> Result<(), ErroDriver>;
    fn enderecos(&self) -> Result<Enderecos, ErroDriver>;
    fn ler_disco(&mut self) -> Result<AnuncioDisco, ErroDriver>;
    fn coletar_logs(&self) -> Result<Vec<LinhaLog>, ErroDriver>;
    fn desmontar(&mut self) -> Result<ProvaDesmontagem, ErroDriver>;
    fn capacidades(&self) -> &Capacidades;
}
```

Operação fora de ordem (conta antes de provisionar,
disco depois de desmontar, provisionar duas vezes) é
erro nomeado, nunca no-op silencioso: o estado da
instância é `NaoProvisionada → Provisionada →
Desmontada`, e a trait é a única porta.

## Erros nomeados

Os oito da SPEC-001, como variantes de `ErroDriver`
com código estável em texto (`ERR_PROVISIONAMENTO`,
`ERR_PORTA_NAO_ABRIU`, `ERR_CONTA`, `ERR_ENDERECO`,
`ERR_DISCO`, `ERR_LOG_INDISPONIVEL`, `ERR_DESMONTAGEM`,
`ERR_CAPACIDADE_NAO_DECLARADA`), cada um carregando a
evidência em texto. Erro fora da lista é defeito do
driver.

## Itens da suíte de contrato

A suíte confere, nesta ordem, e nomeia cada item:

1. `capacidades-declaradas` — o manifesto existe e é o
   mesmo antes e depois de provisionar.
2. `provisionar` — o pedido é aceito e a instância muda
   de estado.
3. `enderecos` — endereços presentes, portas distintas
   e não-zero pros transportes declarados.
4. `criar-conta` — conta criada aparece no estado do
   driver (segunda criação da mesma conta é `ERR_CONTA`).
5. `disco` — o anúncio cru contém a identidade do
   domínio provisionado.
6. `logs` — há linhas de log desde o provisionar, em
   ordem de instante.
7. `desmontar` — a prova de desmontagem confere os três
   fatos (processo, portas, diretório) **e o efeito**:
   depois dela, endereços e criação de conta viram erro
   nomeado. Prova completa sem efeito reprova neste
   item — é o caso do driver quebrado do aceite.
8. `pos-desmontagem` — os logs sobrevivem à desmontagem
   e seguem coletáveis: o pacote de auditoria se monta
   com a instância já desmontada. É a única operação
   válida no estado `Desmontada`; todas as outras são
   erro nomeado, nunca sucesso.

O aceite do ticket pede os dois lados: o driver falso
passa nos 8 itens; um driver cuja desmontagem não
desmonta falha no item 7 (e a suíte aponta o item, não
um genérico "falhou").

## O driver falso

O `DriverFalso` simula um SUT mínimo em memória:
provisiona instantaneamente, guarda contas num mapa,
monta o anúncio disco a partir das capacidades
declaradas e do domínio, registra log a cada operação e
"prova" a desmontagem virando o próprio estado — a
prova dele é sobre o estado simulado, e a suíte o trata
como trataria um driver real. Ele é a régua mecânica:
driver real novo só entra na matriz passando pela mesma
`executar_suite`.
