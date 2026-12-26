# Transcript da rodada 2026-12-26-pos-migracao

Comando: `runner --trilha contrato:falso --trilha c2s:prosody --trilha c2s:burburinho --trilha s2s:federacao --trilha s2s:federacao-le --trilha s2s:prosody --trilha s2s:burburinho --trilha c2s:burburinho-protoxeps --trilha c2s:cochicho-protoxeps --trilha c2s:burburinho-muc --trilha c2s:cochicho×prosody --trilha c2s:cochicho×burburinho --trilha c2s:cochicho-via-sereno`

Trilhas executadas:

- `contrato:falso` — driver falso (referência do contrato, em memória)
- `c2s:prosody` — Prosody 0.12.4-1build3 (pinado)
- `c2s:burburinho` — Burburinho (commit cf818663e775d1f97474cd550bfad1dc354f452a)
- `s2s:federacao` — Prosody 0.12.4-1build3 (alfa.test) × Burburinho commit cf818663e775d1f97474cd550bfad1dc354f452a (beta.test), certificados completos
- `s2s:federacao-le` — Prosody 0.12.4-1build3 (alfa.test) × Burburinho commit cf818663e775d1f97474cd550bfad1dc354f452a (beta.test), certificados estilo Let's Encrypt
- `s2s:prosody` — Prosody 0.12.4-1build3 (pinado) × peer roteirizado
- `s2s:burburinho` — Burburinho (commit cf818663e775d1f97474cd550bfad1dc354f452a) × peer roteirizado
- `c2s:burburinho-protoxeps` — Burburinho (censo de ProtoXEPs, sem execução no fio)
- `c2s:cochicho-protoxeps` — Cochicho via Lauda (censo de ProtoXEPs, com o harness do #12)
- `c2s:burburinho-muc` — Burburinho (commit c2f3d0232e99f8065e65234070aaddaf0655a98a)
- `c2s:cochicho×prosody` — Cochicho (cochicho-core do Lauda, commit 446499999e52) × Prosody 0.12.4-1build3 (pinado)
- `c2s:cochicho×burburinho` — Cochicho (cochicho-core do Lauda, commit pinado) × Burburinho (sem via WebSocket)
- `c2s:cochicho-via-sereno` — Cochicho via Sereno (bouncer sem implementação na versão medida)

Rodada completa: nenhuma falha. Divergências nomeadas, quando há, estão no placar com o ticket de cada uma.
