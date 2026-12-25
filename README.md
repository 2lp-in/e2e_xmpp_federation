# e2e_xmpp_federation

Instrumento E2E de XMPP: bancada descartável e multi-servidor
pra provar cliente-servidor (c2s) e servidor-servidor (s2s)
de ponta a ponta, nos moldes do `e2e_ap_federation`.

## O desenho (v2, aprovado em 2026-12-24)

- **Sem sparring:** nenhum servidor de produção, domínio
  público ou conta real é ponta de teste. Servidor real
  não é ambiente de teste.
- **Tudo descartável:** cada sistema sob teste sobe do
  zero pela bancada, configurado por ela, e é desmontado
  no fim da rodada, com a desmontagem provada.
- **Dois estágios:** P, com agente validador e peer s2s
  roteirizado nossos; R, contra implementações reais.
- **Uma coreografia só** pra c2s e s2s: login, roster,
  presença, mensagem, offline, arquivo (MAM), carbons,
  retomada; no s2s, descoberta, EXTERNAL e dialback.
- **Matriz da onda 1:** Prosody, ejabberd e Openfire
  (bases distintas), o Burburinho como primeiro sistema
  sob teste, e os próprios Cochicho (cliente) e Sereno
  (bouncer) já nesta onda.
- **Auditoria por rodada:** placar item a item, logs e
  anúncios lidos em `docs/sessions/<data>-<id>/`.
- A especificação permanente e o desenho vigente é a
  [SPEC-001](docs/spec/SPEC-001-protocolo-e2e-xmpp.md);
  o plano vive nos tickets deste repo.

## Conformidade GOST

Este projeto adota a norma **[GOST](https://gost.2lp.in)** e o perfil **[Lilya](https://lilya.2lp.in)** (`2.5.0`).
- **Linguagens:** `rust`
- **Licença:** `GPL-3.0`

```bash
cccp check --strict
```

Desenvolvido com carinho travesti e rigor de engenharia no ecossistema [lumen.pink](https://lumen.pink).
