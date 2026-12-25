# O peer s2s roteirizado (ticket #4)

A outra ponta da federação no estágio P: um servidor XMPP
de bancada, nosso, que estabelece federação de verdade com
o sistema sob teste e encena os cenários de autenticação
entre servidores da SPEC-001 (coreografia s2s S1–S7). Como
o agente c2s (ticket #3), fala o protocolo stanza a stanza
sobre socket cru — nenhuma biblioteca de cliente/servidor
XMPP — reutilizando o leitor de XML, o transporte TLS e os
erros nomeados do agente.

## Peças

- `src/peer/cert.rs` — a CA da bancada s2s e as variantes de
  certificado por cenário:
  - `Completo`: folha com EKU serverAuth **e** clientAuth,
    emitida pela CA da bancada;
  - `EstiloLetsEncrypt`: folha **só serverAuth**, emitida
    pela CA da bancada — a regressão do burburinho#50 (o par
    não pode exigir clientAuth de quem apresenta um
    certificado válido pro domínio);
  - `NaoConfiavel`: folha autoassinada fora da CA — o
    cenário de recusa.
- `src/peer/mod.rs` — o `Peer`: escuta em 5269 (STARTTLS) e
  5270 (Direct TLS) e conecta nas mesmas portas do outro
  lado; domínios locais configurados; segredo de dialback
  por instalação, nunca escrito em log nem em relatório.
- `src/peer/sessao.rs` — a negociação de stream s2s e o
  roteiro de stanzas de uma sessão estabelecida.

## Autenticação: o caminho fica registrado

Cada stream estabelecido anota o caminho que **de fato**
autenticou (`CaminhoAutenticacao::Externo` ou
`::Dialback`), e o cenário lê esse registro — se caiu pra
dialback, é dialback que se escreve, sem maquiagem.

1. **SASL EXTERNAL (principal)**. Sobre o TLS, quem conecta
   apresenta o certificado do seu domínio; quem recebe
   valida a cadeia até a CA da bancada e confere que o
   certificado é **do domínio declarado** no stream
   (nome do certificado = domínio). A validação aceita EKU
   serverAuth — exigir clientAuth é o defeito do
   burburinho#50 e a variante EstiloLetsEncrypt existe pra
   ele não voltar. Com EXTERNAL aceito, o stream está
   autenticado sem dialback.
2. **Dialback (XEP-0220)**, nos quatro papéis: quem origina
   envia `db:result` com a chave; quem recebe valida
   abrindo um segundo stream ao servidor autorizante e
   perguntando `db:verify`; o autorizante responde
   `db:valid`/`db:invalid` conferindo a chave; só então o
   `db:result` recebe `type='valid'`. A chave é
   `base64(SHA-256(segredo ‖ id ‖ de ‖ para))` — o segredo
   é da instalação da bancada e não aparece em log,
   relatório nem pacote de auditoria.
3. **Política `s2s_segura`**: com ela ligada, certificado
   fora da CA é recusa nomeada (`ERR_S2S_CERT`) e não há
   queda silenciosa pra dialback quando o EXTERNAL falha
   por certificado: a falha é a medida.

## Roteiro de stanzas

Numa sessão estabelecida, o peer envia e espera: mensagem
e presença cruzando nos dois sentidos; `disco#info` e
`disco#items` com resposta do outro lado; e os erros de
federação nomeados:

- stanza pra domínio que o outro lado não serve →
  `host-unknown` de volta;
- mensagem pra domínio inexistente (sem rota nem escuta) →
  o peer devolve ao remetente local o erro
  `remote-server-not-found`;
- as falhas de negociação têm códigos próprios:
  `ERR_S2S_CERT` (certificado recusado), `ERR_S2S_DIALBACK`
  (chave inválida ou verify recusado), `ERR_S2S_STREAM`,
  `ERR_S2S_TLS`, `ERR_S2S_TIMEOUT`.

## Cenários do aceite (tests/peer.rs)

Dois `Peer` frente a frente (o contraparte roteirizado) e,
na perna do Burburinho descartável, o servidor real no
harness do ticket #9:

1. EXTERNAL nos dois sentidos com certificado Completo —
   caminho registrado Externo dos dois lados.
2. EXTERNAL com certificado EstiloLetsEncrypt — aceito,
   caminho Externo (regressão do burburinho#50).
3. Certificado NaoConfiavel sob `s2s_segura` — recusa
   nomeada `ERR_S2S_CERT`, nenhum stream estabelecido.
4. Dialback completo (sem EXTERNAL oferecido): os quatro
   papéis exercitados, caminho registrado Dialback, stanza
   cruza depois do `valid`.
5. Dialback com chave errada — `db:invalid`, stream
   recusado com `ERR_S2S_DIALBACK`.
6. Mensagem e presença cruzando nos dois sentidos; disco
   info/items respondidos.
7. Erros: `host-unknown` e `remote-server-not-found`
   nomeados nas stanzas de erro.
