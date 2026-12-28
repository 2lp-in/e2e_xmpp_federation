# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.0] - 2026-12-28

### Features
- **cochicho:** medição OM1–OM3 com o device OMEMO dirigido pela ponta (ref #57 - ph5)
- medição MUC4–MUC8 no degrau 4 completo: trilha 8/8 passa (closes #56 - ph9)
- **muc:** medição MUC4–MUC8 no fio contra o degrau 4 completo (ref #56 - ph5)
- **sereno:** pino no merge do sereno#17 (d23417a47a5c) e detalhe das células via Sereno com o gate atual: serviço montado sem ticket (ref #55 - ph5)
- **runner:** de_epoch extraída de hoje_e_id sem mudar o comportamento; suíte verde: lib 86/86, binário 6/6, dublês do contrato 11/11, orquestração 10/10, processo 5/5 (ref #28 - ph5)
- test(mutacao): dívida de mutação do #11 fechada: DNS e federação com escapados mortos ou nomeados (closes #30 - ph9)
- Openfire descartável na bancada: driver, rodadas c2s/s2s e matriz (closes #8 - ph9)
- **servidores:** driver do Openfire: imagem pinada, setup pelo assistente HTTP, contas pelo console, PLAIN sobre TLS e trilhas contrato/c2s/s2s (ref #8 - ph5)
- ejabberd descartável na bancada: driver, rodadas c2s/s2s e matriz (closes #7 - ph9)
- chore (ref #7 - ph6)
- feat (ref #7 - ph5)
- test (ref #7 - ph4)
- doc (ref #7 - ph3)
- Sereno como sistema sob teste: harness descartável do bouncer medindo o esqueleto (closes #13 - ph9)
- **sereno:** harness do Sereno: artefato pinado em cache, sonda de processo e trilha via-sereno executada (ref #13 - ph5)
- Cochicho como cliente c2s sob teste: harness próprio, trilhas medidas e censo virado (closes #12 - ph9)
- **clientes:** harness do Cochicho: ponta nativa sobre o cochicho-core, trilhas c2s e censo do cliente (ref #12 - ph5)
- **muc:** trilha MUC medindo o degrau entregue contra o commit dele (ref #27 - ph5)
- **xeps:** censo de ProtoXEPs como trilhas da matriz (ref #24 - ph5)
- matriz consolidada viva no runner (closes #23 - ph9)
- **runner:** runner mantém a matriz consolidada (ref #23 - ph5)
- **runner:** matriz consolidada mantida pelo runner (ref #23 - ph3)
- runner de comando unico e pacote de auditoria em matriz (closes #10 - ph9)
- biblioteca de rodadas (contrato, c2s e s2s como roteiros), placar em matriz, pacote de auditoria e o binario runner (ref #10 - ph5)
- feat(servidores): harness descartável do Burburinho + driver (closes #9 - ph9)
- driver do Burburinho descartavel com rodadas c2s e s2s verdes, divergencias nomeadas com guarda (burburinho#67, #68) e correcoes de bancada (disco s2s do peer, leitura da segunda stanza no C8) (ref #9 - ph5)
- feat(servidores): harness descartável do Prosody + driver (closes #6 - ph9)
- driver do Prosody garante travessia dos ancestrais da instancia (ref #6 - ph7)
- testes do Prosody serializados contra flakiness de carga (ref #6 - ph6)
- driver do Prosody descartavel com rodadas c2s e s2s verdes e achados de integracao (ref #6 - ph5)
- testes do aceite do Prosody: contrato, rodada c2s e rodada s2s (ref #6 - ph4)
- desenho do harness do Prosody: driver do contrato, instancia descartavel e rodadas c2s e s2s (ref #6 - ph3)
- feat(agente): peer s2s roteirizado — EXTERNAL, dialback e certificado estilo Let's Encrypt (closes #4 - ph9)
- testes de discriminacao da fase 7: esperas que recusam meio-caso, dialback sem arrasto pro EXTERNAL, host-unknown na volta e a folha conferida por dominio (ref #4 - ph7)
- unificar a divisao dos streams TLS cliente e servidor numa macro so (ref #4 - ph6)
- implementar o peer s2s: EXTERNAL com verificador serverAuth, dialback nos quatro papeis, roteiro de stanzas e erros nomeados (ref #4 - ph5)
- testes do peer s2s: EXTERNAL, estilo LE, recusa sob segura, dialback e erros de federacao (red) (ref #4 - ph4)
- desenho do peer s2s: EXTERNAL, dialback nos quatro papeis, certificados por cenario e caminho registrado (ref #4 - ph3)
- feat(agente): agente validador c2s em Rust (estágio P) — coreografia C1–C8 crua por socket, SCRAM-SHA-256, SM com retomada (closes #3 - ph9)
- fechar a fase 7: evidencia do erro sob teste e os dois mutantes do leitor XML mortos por testes dedicados (ref #3 - ph8)
- testes de discriminacao da fase 7: unidades do leitor XML e do SCRAM, esperas que recusam meio-caso, confirmacao e queda com efeito observavel (ref #3 - ph7)
- extrair negociar_starttls compartilhada entre conexao nova e retomada (ref #3 - ph6)
- implementar o agente validador c2s (socket cru, stanza, SCRAM-SHA-256, SM) e o servidor falso de bancada (ref #3 - ph5)
- **agente:** desenho do agente validador c2s (ref #3 - ph3)
- contrato de driver, driver falso e suíte de contrato (closes #5 - ph9)
- **drivers:** contrato de driver, driver falso e suíte de contrato (ref #5 - ph5)
- **drivers:** desenho de implementação do contrato de driver (ref #5 - ph3)

### Bug Fixes
- **servidores:** espera do disco vira laço com prazo total, portas do ejabberd com 300 s e recepção s2s dele com 30 s: três prazos da bancada calibrados pela medição da validação (comentários 27710, 27747 e 27754 do ticket) (ref #7 - ph7)
- conserto da subida do Prosody: run_as_root e prazo no ctl (closes #21 - ph9)
- **servidores:** run_as_root na config de bancada e prazo da bancada no prosodyctl (ref #21 - ph5)
- **c7:** guarda do C7 mede a forma que chegar (ref #37 - ph5)
- **servidores:** prosody persistente na home destrava o ciclo (ref #23 - ph7)

### Refactoring
- **burburinho:** sorteio das quatro portas extraído pra sortear_portas, sem mudar comportamento: suíte da lib 86/86 (ref #25 - ph5)
- **rodada:** guarda de repetição, predicado de caminho e combinador de provas viram funções nomeadas injetáveis, sem mudar comportamento: suíte da lib 73/73 (ref #30 - ph5)
- **sereno:** hygiene: if colapsável vira cadeia de let no leitor de portas da sonda (ref #13 - ph8)
- **clientes:** hygiene: RetomadaSm agrupa os dados da retomada (8 argumentos viram 6) e closure redundante fora (ref #12 - ph8)
- **runner:** histórico preserva a ordem publicada (ref #23 - ph6)
- rodadas dos testes dos drivers chamam a biblioteca; C5 registra a tentativa de sincronizacao por presenca (ref #10 - ph6)
- **drivers:** alinhar o desenho ao contrato implementado e limpar o falso (ref #5 - ph6)

### Documentation
- **cochicho:** spec da medição OM1–OM3 com o device OMEMO na main do Lauda (ref #57 - ph3)
- **muc:** spec da medição MUC4–MUC8 contra o degrau 4 completo (ref #56 - ph3)
- **sereno:** desenho da remedição do #55: pino no merge do sereno#17, store e transporte entregues como módulos, gate atual é o serviço montado (API e sessão) sem ticket no repo do Sereno (ref #55 - ph3)
- **openfire:** desenho do fechamento da dívida de mutação do #8: openfire.rs nas linhas de unidade e lenta, autenticar do agente à mão contra a trilha do PLAIN, runner coberto pelo #28 (ref #48 - ph3)
- **ejabberd:** desenho do fechamento da dívida de mutação do #7: driver do ejabberd nas linhas de unidade e lenta em shards, fatia de rodada/mod.rs nas linhas rápidas, fatias c2s/s2s cobertas pela avaliação integral do #28 (ref #46 - ph3)
- **runner:** desenho do fechamento da dívida de mutação do #10: dublês de um defeito no contrato, data pura e processo no binário, shards lentos pros roteiros (ref #28 - ph3)
- **burburinho:** desenho do fechamento da dívida de mutação do #9: 71 mutantes do arquivo atual em duas linhas, rápida e lenta (ref #25 - ph3)
- **rodada:** desenho do fechamento da dívida de mutação do #11: sondas de fio do DNS, tabela e ciclo de vida, guarda injetável e tabela-verdade (ref #30 - ph3)
- **servidores:** desenho do harness do Openfire fechado pela medição do spike: montagens por subdiretório, assistente HTTP, contas pelo console, PLAIN sobre TLS (ref #8 - ph3)
- **c2s:** régua de repetição registrada: o desenho do endurecimento do C5 e do disco (ref #35 - ph3)
- **aceite:** registro expresso da proibição de bancada ao vivo em docs/sereno.md, com remissão no docs/cochicho.md (ref #14 - ph5)
- **aceite:** desenho da rodada de aceite do par: duas trilhas, um pacote e o registro da proibição de bancada ao vivo (ref #14 - ph3)
- **sereno:** desenho do harness do Sereno: sonda do artefato, trilha via-sereno executada e estado de estreia (ref #13 - ph3)
- **servidores:** run_as_root e prazo do prosodyctl: o desenho do conserto (ref #21 - ph3)
- **cochicho:** desenho do harness do Cochicho e o estado de estreia por linha (ref #12 - ph3)
- **c7:** sucessão da régua do C7 registrada (ref #37 - ph3)
- **muc:** desenho da trilha MUC e o estado de estreia por linha (ref #27 - ph3)
- **xeps:** cadastro das linhas de ProtoXEP e o censo de estreia (ref #24 - ph3)
- adendo de trilhas e matriz consolidada (closes #22 - ph9)
- **spec:** adendo de trilhas e matriz consolidada (ref #22 - ph3)
- desenho da rodada inaugural: federacao SUT x SUT com DNS de bancada compartilhado (ref #11 - ph3)
- desenho do runner: comando unico, coreografia como biblioteca e pacote de auditoria em matriz (trilhas x funcoes) (ref #10 - ph3)
- desenho do harness do Burburinho: commit como artefato, confianca por SSL_CERT_FILE, DNS de bancada em namespace de montagem (ref #9 - ph3)
- SPEC-001 do instrumento E2E de XMPP concluída (closes #2 - ph9)
- **spec:** SPEC-001 — especificação permanente do instrumento E2E de XMPP (ref #2 - ph3)

### Testing
- **cochicho:** mutação do diff: 52 mutantes, 37 mortos, 5 escapados nomeados, 10 inviáveis (ref #57 - ph7)
- **cochicho:** rodada do pacote 2026-12-27-omemo-cochicho e matriz regenerada (ref #57 - ph6)
- **cochicho:** vermelho: OM1–OM3 medidos e pino novo no aceite do Cochicho (ref #57 - ph4)
- **muc:** mutação do diff: 110 mutantes, 86 mortos, 20 escapados nomeados, 4 inviáveis (ref #56 - ph7)
- **muc:** rodada do degrau 4 completo: pacote 2026-12-27-muc-degrau4 e matriz regenerada (ref #56 - ph6)
- **muc:** aceite novo da trilha MUC: MUC1–MUC8 medidos no commit do degrau completo (ref #56 - ph4)
- remedição do Sereno no commit atual: pino d23417a, células remedidas, gate atual é o serviço sem ticket (closes #55 - ph9)
- **mutacao:** mutação do diff do #55: 1 mutante no diff, inviável (TrilhaResultado sem Default, E0277); registro em docs/sereno.md (ref #55 - ph7)
- **sereno:** rodada da remedição: pacote 2026-12-27-remedicao-sereno e matriz consolidada com as células via Sereno no commit d23417a47a5c (ref #55 - ph6)
- **sereno:** vermelho da remedição: pino d23417a47a5c, detalhe com gates fechados e serviço sem ticket, sobreposição fb3698e (ref #55 - ph4)
- fechamento da dívida de mutação do #8: openfire.rs avaliado, agente verificado à mão, nomeados registrados (closes #48 - ph9)
- **mutacao:** mutação do #48 avaliada: openfire.rs 161 (136 pegos, 22 inviáveis, 3 nomeados), agente autenticar 7 (6 mortos à mão, 1 nomeado); resultado em docs/openfire.md; hygiene verde, check 33/35 (ref #48 - ph7)
- **openfire:** caso do espaço em url_codificar (o braço que a linha lenta não discrimina) e verde da unidade nova do openfire (ref #48 - ph5)
- **openfire:** unidade nova no openfire.rs: fronteiras do cliente HTTP (deschuncar que fecha exato, resposta bruta com chunked só pelo valor, caminho da URL nos 4 formatos, campos_input em ordem, achar, form) e a família dos drivers (pem, porta, logs, ambiente_refs) (ref #48 - ph4)
- **mutacao:** mutação do #46 avaliada: ejabberd.rs 62 (46 pegos, 13 inviáveis, 3 nomeados), rodada/mod.rs 57 (48 pegos, 9 inviáveis, 0 nomeados); resultado permanente em docs/ejabberd.md; hygiene verde, check na baseline 33/35 (ref #46 - ph7)
- **rodada:** teste do detalhe no placar do pacote (morta do mutante sem ! de escrever_pacote, provada à mão) e evidência da fase 6: todos os alvos verdes por alvo nesta janela, com a célula C5 do Burburinho intermitente na família do burburinho#65 (passa e reprova entre execuções, inclusive 11/11 e 3/3 nas últimas) (ref #46 - ph6)
- **rodada:** unidade em rodada/mod.rs (o arquivo não tinha nenhuma): rótulos e detalhes por variante, nomes de trilha, primeira falha, código de saída, teto exato da repetição, parada do roteiro e conteúdo do placar — mira nos 29 escapados da linha rápida (ref #46 - ph5)
- **ejabberd:** unidade nova no ejabberd.rs pros escapados mortos por unidade: pem byte a byte com quebra de 64, porta_livre ligável, ler_logs_do_arquivo enumerando de 1, rabo_do_log com as 5 últimas ao contrário — 12/12 no arquivo (ref #46 - ph4)
- fechamento da dívida de mutação do #10: 204 mutantes avaliados, escapados nomeados um a um (closes #28 - ph9)
- **mutacao:** mutação do #28 avaliada nas 4 fatias: 204 mutantes, 150 pegos, 28 inviáveis, 4 por não-terminação provados à mão, 22 nomeados um a um em docs/runner.md (guardas de repetição do handshake, prosa de evidência, ramo inalcançável de de_epoch, C7 do Openfire) (ref #28 - ph7)
- **mutacao:** vermelho do #28: dublês de um defeito dirigindo executar_contrato (oito itens sob defeito injetado), testes de processo do binário runner e unidade de de_epoch — esta ainda não existe (E0425), é o vermelho (ref #28 - ph4)
- test(burburinho): mutação do driver avaliada em duas linhas: 57/73 pegos e 5 escapados nomeados (closes #25 - ph9)
- **burburinho:** mutação do arquivo em duas linhas: 57/73 pegos, 11 inviáveis, 5 escapados nomeados um a um (ref #25 - ph7)
- **burburinho:** unidade do driver: funções puras, estado não provisionado e o sorteio de portas que ainda não existe: vermelho por construção (ref #25 - ph4)
- **mutacao:** mutação das fatias do #30: dns.rs 43/49 pegos com 4 equivalências nomeadas, diff da federação 8/14 com a guarda morta à mão e 3 escapados nomeados (ref #30 - ph7)
- **mutacao:** sondas de fio do DNS, tabela e ciclo de vida, guarda de repetição roteirizada e tabela-verdade: vermelho por construção nos ajudantes que faltam (ref #30 - ph4)
- **servidores:** mutação do diff: fatia avaliada, conferir_imagem morto por unidade, restante nomeado no #48 (ref #8 - ph7)
- **servidores:** rodada de estreia do Openfire: c2s e s2s verdes, pacote e matriz atualizados (ref #8 - ph6)
- **servidores:** aceite do Openfire: contrato, c2s com C6 declarado e s2s EXTERNAL, vermelho por construção (ref #8 - ph4)
- **servidores:** mutação do diff: janela de validade dos certificados coberta por unidade (ref #7 - ph7)
- **servidores:** mutação do diff: ambiente_refs coberto por unidade (o mutante escapado da corrida dirigida) (ref #7 - ph7)
- **servidores:** mutação do diff: nome da imagem do pino e DER da fonte cobertos por unidade (ref #7 - ph7)
- **servidores:** mutação do diff: configuração do ejabberd extraída pura e coberta por unidade; binário do runner cobrado por teste de processo (ref #7 - ph7)
- **c2s:** #35 validado sobre a bancada conteinerizada do #39 (ref #35)
- C5 e disco endurecidos com a régua de repetição registrada (closes #35 - ph9)
- **c2s:** mutação do diff: 36 mutantes, nenhum escapado (ref #35 - ph7)
- **bench:** mutação do diff: fatia conteiner.rs executada, escapados mortos por testes novos, fronteira nomeada (ref #39 - ph7)
- **c2s:** rodada da régua publicada: C5 nas duas trilhas com a tentativa na evidência (ref #35 - ph6)
- **c2s:** régua de repetição registrada aplicada ao C5 e ao disco (ref #35 - ph5)
- **c2s:** aceite do endurecimento do C5 e do disco, vermelho por construção (ref #35 - ph4)
- rodada Sereno/Cochicho: o aceite do par fecha a onda 1 (closes #14 - ph9)
- **rodada:** rodada de aceite do par: pacote 2026-12-26-aceite-par e matriz consolidada regenerada (ref #14 - ph6)
- **aceite:** aceite da rodada do par: placar das duas trilhas e o registro na documentação, vermelho no registro (ref #14 - ph4)
- **sereno:** mutação do diff: bateria nova mata 25 de 39 (7 escapados nomeados, 1 por timeout); banner da sonda perde a linha em branco (ref #13 - ph7)
- **rodada:** rodada do Sereno: pacote 2026-12-26-sereno e matriz consolidada com a trilha via-sereno executada (ref #13 - ph6)
- **sereno:** aceite do Sereno sob teste: sonda do artefato e trilha via-sereno executada, vermelho por construção (ref #13 - ph4)
- **clientes:** mutação do diff: stub de comando_texto morto por testes de unidade; fatia executada e restante nomeado (ref #12 - ph7)
- **rodada:** rodada do Cochicho: pacote 2026-12-26-cochicho e matriz consolidada com as trilhas do cliente (ref #12 - ph6)
- **servidores:** mutação do diff: prazo do ctl sob teste (guarda morre por timeout); escapado nomeado o <= da fronteira (ref #21 - ph7)
- **servidores:** regressão do #21: config de bancada declara run_as_root e a subida escreve o pidfile (ref #21 - ph4)
- **cochicho:** aceite do Cochicho como cliente sob teste, vermelho por construção (ref #12 - ph4)
- [Summary]: A célula C7 foi remedida contra a main do Burburinho pós-correção do burburinho#68 (ticket #37): a guarda do passo passou a medir a forma da entrega em vez de travar a forma divergente, a rodada focada do C7 contra o SUT no commit 3d34b61 mediu a forma corrigida, e a matriz consolidada virou a célula pra passa pelo histórico — a divergência inaugural fica preservada. A coreografia inteira até o C7 segue bloqueada pelo C5 (ticket #35), então a remedição mediu o passo focado, como a tarefa admitia (no mínimo o passo C7). [Solution]: O agente ganha esperar_entrega_bare/EntregaBare, que espera a entrega de uma mensagem de JID bare e classifica a forma (original direto × cópia received); o passo C7 do roteiro usa a classificação — original no recurso principal conferido nas duas formas, received no tablet vira passa, original no tablet segue divergência nomeada burburinho#68, cópia sent cobrada sempre. O passo e a sonda ganharam a barreira de iq na própria sessão do tablet: sem ela, a mensagem do bob podia ser roteada antes de o servidor processar a prioridade −1 e a forma antiga aparecia sem divergência no SUT (medido na primeira publicação, pacote errado apagado antes de commitar). O pacote docs/sessions/2026-12-26-remedicao-c7 publica a rodada focada com o commit do SUT declarado, e a matriz regenerada mostra C7 passa na visão atual (31 passa, nenhuma divergência vigente) com a divergência de 2026-12-25 intacta no histórico. [Decisões Recusadas]: Rodar a remedição só pela coreografia inteira foi recusado depois da medição: o C5 bloqueou a rodada três vezes nesta janela, inclusive contra a main nova, e a tarefa pedia no mínimo o passo C7 — a sonda focada usa as mesmas operações e a mesma classificação da guarda, e o pacote declara que é uma rodada focada. Publicar o primeiro pacote (que mediu a forma antiga) foi recusado: a causa era corrida do cenário, não do SUT — provado pela barreira de iq, com 3/3 verde em seguida; pacote de medição errada não entra no histórico. Medir o dreno da fila offline × prioridade foi recusado, pela fronteira que a frente do Burburinho registrou: é divergência nova a nomear quando a coreografia medir fila × prioridade, fora desta remedição. [Validation]: Aceite tests/remedicao_c7.rs 1/1, verde 3/3 seguidas com a barreira (determinismo conferido). Pacote publicado pela própria sonda (E2E_PACOTE_SAIDA) e matriz conferida linha a linha: visão atual C7 passa (2026-12-26, commit 3d34b61), histórico com a divergência inaugural preservada, totais 74 células/31 passa. Mutação do método novo: 3 mutantes — 1 inviável, 2 escapados da classe nomeada && → || (registro no comentário 26980 e no commit da fase 7). Hygiene verde; check --strict 33/35 no baseline conhecido. Ressalva: a família de contenção do #35 atingiu nesta janela os testes que rodam a trilha c2s:burburinho inteira (o C7 da coreografia não foi alcançado por eles; a guarda nova do roteiro está exercitada pela sonda focada, que compartilha o método de classificação). Sem CI da Gambi neste repo: validação local declarada. (closes #37 - ph9) (closes #37 - ph9)
- **c7:** mutação do diff registrada, escapados na classe nomeada (ref #37 - ph7)
- **c7:** remedição publicada: C7 passa na matriz, histórico preservado (ref #37 - ph6)
- **c7:** aceite focado da remedição do C7, vermelho por construção (ref #37 - ph4)
- [Summary]: A trilha MUC entra na matriz (ticket #27): c2s:burburinho-muc mede no fio as três funções do degrau 4 já entregues pelo Burburinho — descoberta do serviço de salas (MUC1), entrar/sair e presença de ocupante (MUC2), persistência e configuração pelo formulário do dono (MUC3) — e estreia as outras cinco (MUC4–MUC8) como aguardando SUT, cada uma com o gate nomeado no seu ticket de origem (burburinho#75–#79). A matriz consolidada passa a 74 células na visão atual. [Solution]: docs/muc.md cadastra as linhas e a régua da trilha; o agente ganha as operações de sala (disco de serviço, entrar/sair, presença de ocupante, formulário do dono, sala persistente); src/rodada/muc.rs monta a trilha contra o Burburinho descartável no commit do degrau 4 (c2f3d02), aplicado pela sobreposição E2E_BURBURINHO_COMMIT só durante o provisionamento desta trilha — o pino global do driver (cf818663) é anterior ao degrau e segue valendo pras outras trilhas, cada placar declarando a versão que mediu. A rodada publicada (docs/sessions/2026-12-26-muc-burburinho, exit 0) regenerou a matriz: 30 passa, 1 divergência nomeada, 19 sem implementação, 24 aguardando SUT. [Decisões Recusadas]: Mudar o pino global do driver pro commit do degrau foi recusado — ele é a régua das trilhas c2s/s2s já publicadas (inclusive das divergências burburinho#67/#68 medidas contra ele); a sobreposição por trilha mede a versão nova sem reescrever a antiga. Medir a leitura s2s de MUC foi recusado neste ciclo: federação de salas ficou fora do degrau 4 e o cenário multidomain do mesmo servidor não tem harness neste instrumento (um domínio por instância) — o desenho fica em docs/muc.md, sem célula fabricada. Forçar a suíte inteira verde antes do merge foi recusado como régua: a falha do C5 é pré-existente, medida idêntica na main, e ganhou ticket próprio (#35) em vez de espera infinita ou retoque fora de escopo. [Validation]: Aceite tests/muc.rs 2/2 (MUC1–MUC3 passam no fio, MUC4–MUC8 aguardando com gate, pacote entrando na matriz). Rodada real pelo runner publicada com exit 0 e matriz regenerada conferida (74 células). Mutação do diff (61 mutantes): 33 pegos, 7 inviáveis; dos 21 escapados, os de nome() e os de corpo de esperar_ocupante foram mortos por asserções novas (recorrida da fatia mod.rs: 2 pegos, 1 inviável, 0 escapados) e os restantes ficam nomeados no commit da fase 7 em duas classes (afrouxamento && → || nos predicados de espera — equivalentes no tráfego destas trilhas, classe já presente na casa — e caminho de erro/repetição de conexão, gêmeos dos de c2s.rs). Hygiene verde; check --strict 33/35 no baseline conhecido. Ressalva: rodada_c2s_com_o_agente_validador falha no passo C5 (timeout da entrega offline) nesta janela — falha idêntica na main ad3ef22 em worktree limpa, família de contenção do #21, registrada no ticket #35; não é regressão deste diff, que não toca c2s nem o driver. Sem CI da Gambi neste repo: validação local declarada. (closes #27 - ph9) (closes #27 - ph9)
- **muc:** mutação do diff: escapados mortos por conteúdo, classes nomeadas (ref #27 - ph7)
- **muc:** rodada MUC publicada contra o commit do degrau (ref #27 - ph6)
- **muc:** aceite da trilha MUC, vermelho por construção (ref #27 - ph4)
- [Summary]: As trilhas de ProtoXEPs/XEPs entram na matriz como cenários de censo (ticket #24): as 19 linhas de função da primeira leva (burburinho#43–#49 no servidor, lauda#283–#287 no cliente) estreiam com o estado que a fonte sustenta — servidor sem implementação, cliente aguardando o harness do Cochicho — e a matriz consolidada passa a 66 células na visão atual. [Solution]: docs/xeps.md cadastra as linhas observáveis por família (CL, FV, CI, SV, SC) e a régua de saída do censo; src/rodada/censo.rs carrega o mesmo cadastro como dado do instrumento e o expõe nas trilhas c2s:burburinho-protoxeps e c2s:cochicho-protoxeps do runner; o placar da rodada passou a listar também as funções fora da coreografia canônica, na ordem da consolidação; a rodada de censo publicada (docs/sessions/2026-12-26-censo-protoxeps) regenerou a matriz: 27 passa, 1 divergência nomeada, 19 sem implementação, 19 aguardando SUT. [Decisões Recusadas]: Medir as ProtoXEPs agora com cenários de fio foi recusado — não há implementação em nenhum dos 12 tickets de origem (conferidos abertos, sem namespace da leva no código), e célula executada contra o nada viraria falha inventada; o censo com fonte nomeada é o estado honesto e vira a régua de partida. Inventar os namespaces das demais famílias foi recusado: só o dos canais leves consta do desenho do Burburinho; os outros entram no cadastro quando a implementação os anunciar. A leitura s2s das linhas de ProtoXEP foi recusada nesta leva: a asserção das ProtoXEPs é cliente-contra-servidor, e federação de função sem implementação não tem o que rotear. [Validation]: Aceite tests/xeps.rs 4/4 (catálogos com fonte e gate nomeados, rodada de censo sem falha entrando na matriz, nomes de trilha e placar). Suíte completa no head: 92/92 em 15 binários. Rodada real pelo runner: pacote 2026-12-26-censo-protoxeps com exit 0 e a matriz regenerada conferida (66 células na visão atual). Mutação do diff em fatias: censo/placar 13 mutantes — 7 pegos, 6 inviáveis, 0 escapados após o teste novo de nome/placar; a fatia do binário runner (2 mutantes de função inteira) não executou porque a baseline sem mutação estourou o prazo duas vezes sob a carga da VM compartilhada — registrado no commit da fase 7, com o argumento determinístico das asserções de código de saída. Hygiene verde; cccp check --strict 33/35 no baseline conhecido (banner do README e hook commit-msg desta VM). Sem CI da Gambi neste repo: validação local declarada. (closes #24 - ph9) (closes #24 - ph9)
- **xeps:** mutação do diff sem escapados na fatia executável (ref #24 - ph7)
- **xeps:** rodada de censo das ProtoXEPs publicada (ref #24 - ph6)
- **xeps:** aceite do censo de ProtoXEPs, vermelho por construção (ref #24 - ph4)
- **runner:** testes que eliminam os mutantes sobreviventes do diff (ref #23 - ph7)
- **runner:** testes da matriz consolidada e dos censos (ref #23 - ph4)
- feat: rodada inaugural SUT x SUT e pacote em matriz (closes #11 - ph9)
- chore: hygiene verde (fmt/clippy -D warnings) e CHANGELOG da rodada inaugural; cccp check 33/35 no baseline conhecido (ref #11 - ph8) (ref #11 - ph8)
- test: mutacao do diff: fatia dns.rs + rodada/federacao.rs avaliada (74 mutantes: 36 pegos, 10 inviaveis, 28 escapados nomeados); divida registrada no #30 (ref #11 - ph7) (ref #11 - ph7)
- docs: pacote da rodada inaugural em docs/sessions/2026-12-25-inaugural: matriz completa, C7 como divergencia nomeada burburinho#68, exit 0 (ref #11 - ph6) (ref #11 - ph6)
- feat: federacao SUT x SUT: DNS compartilhado da rodada, local-data do Prosody e trilhas s2s:federacao/federacao-le (ref #11 - ph5) (ref #11 - ph5)
- aceite da federacao SUT x SUT: S1/S2/S3 nos dois sentidos e S4 em estilo Lets Encrypt (ref #11 - ph4)
- mutacao do diff: fatia rodada/mod.rs + rodada/contrato.rs avaliada; 13 escapados mortos por testes novos, 8 nomeados (ref #10 - ph7)
- testes do runner: matriz do placar, pacote completo, falha injetada que para e desmonta, e rodada real com as duas trilhas c2s (ref #10 - ph4)
- mutacao do diff: fatia peer/prosody avaliada (5 pegos, 6 inviaveis, 5 escapados nomeados) e fatia burburinho registrada como divida no #25 (ref #9 - ph7)
- aceite do Burburinho: contrato, rodada c2s C1-C8 e rodada s2s com EXTERNAL, estilo Let's Encrypt e dialback (ref #9 - ph4)
- teste de discriminacao do mutante escapado: presenca com prioridade vista pela terceira conta (ref #6 - ph7)
- **agente:** coreografia c2s e servidor falso roteirizado (red) (ref #3 - ph4)
- **drivers:** testes que matam os mutantes escapados da suíte (ref #5 - ph7)
- **drivers:** suíte de contrato e driver quebrado (red) (ref #5 - ph4)

### Maintenance
- **higiene:** higiene do #57: suíte completa verde e check 33/35 na baseline (ref #57 - ph8)
- **muc:** medição MUC4–MUC8 contra o degrau 4 completo do Burburinho (#56)' (#59) from feat/56-medicao-muc4-muc8-contra-o-degrau-4-completo-do-burburinho into main
- **higiene:** higiene do #56: suíte completa verde e check 33/35 na baseline (ref #56 - ph8)
- **remedição:** trilha via Sereno remedida no commit atual do Sereno (d23417a) (#55)' (#58) from test/55-censo-dos-gates-externos-e-remedicao-da-trilha-via-sereno-no-commit-atual into main
- **higiene:** higiene do #55: teste do Cochicho preso no detalhe velho (#13) atualizado pra remedição (#55); suíte completa verde e check 33/35 (ref #55 - ph8)
- **mutação:** fechamento da dívida do #8 — openfire.rs avaliado e agente verificado (#48)' (#54) from test/48-completar-a-mutacao-do-diff-do-8-fluxo-do-driver-do-openfire-e-cliente-http-do-console into main
- **mutação:** fechamento da dívida do #7 — ejabberd.rs e rodada/mod.rs avaliados (#46)' (#53) from chore/46-avaliar-o-restante-do-diff-do-7-fluxo-do-driver-e-fatias-de-rodada into main
- fechamento da dívida de mutação do #7: ejabberd.rs e rodada/mod.rs avaliados, nomeados registrados (closes #46 - ph9)
- **mutacao:** fechamento da dívida do #10 — contrato, runner e roteiros avaliados (#28)' (#52) from test/28-completar-a-mutacao-do-diff-do-10-binario-runner-roteiros-c2s-s2s-e-predicados-de-contrato into main
- **clippy:** módulo de testes do runner pro fim do arquivo: clippy --all-targets sem warnings (items-after-test-module), fmt limpo, binário reverde 6/6 (ref #28 - ph6)
- **fmt:** higiene da fase 6 do #28: cargo fmt nos arquivos novos; clippy limpo; alvos afetados reverdes (ref #28 - ph6)
- **burburinho:** mutação do driver avaliada em duas linhas: 57/73 pegos e 5 escapados nomeados (closes #25)' (#51) from test/25-completar-a-mutacao-do-diff-do-9-em-src-burburinho-rs-111-mutantes-com-a-ma into main
- **burburinho:** portão de qualidade: hygiene verde (fmt + clippy sem warnings) e check na baseline conhecida (ref #25 - ph8)
- **mutacao:** dívida de mutação do #11 fechada: DNS e federação com escapados mortos ou nomeados (closes #30)' (#50) from feat/30-divida-de-mutacao-do-11-28-escapados-nomeados-em-src-dns-rs-e-src-rodada-federacao-rs into main
- **mutacao:** portão de qualidade: hygiene verde (fmt + clippy sem warnings) e check na baseline conhecida (ref #30 - ph8)
- Openfire descartável na bancada: driver, rodadas c2s/s2s e matriz (closes #8)' (#49) from feat/8-harness-descartavel-do-openfire-driver into main
- **servidores:** portão de qualidade: hygiene verde (fmt + clippy) e check na baseline conhecida (ref #8 - ph8)
- ejabberd descartável na bancada: driver, rodadas c2s/s2s e matriz (closes #7)' (#47) from feat/7-harness-descartavel-do-ejabberd-driver into main
- **servidores:** portão de qualidade: hygiene verde no head final (fmt do teste da janela) (ref #7 - ph8)
- **servidores:** portão de qualidade: hygiene verde (fmt + clippy sem warnings) (ref #7 - ph8)
- **c2s:** C5 e disco endurecidos com a régua de repetição registrada (closes #35)' (#45) from test/35-passo-c5-da-trilha-do-burburinho-sensivel-a-contenc into main
- main (bancada conteinerizada do #39) na branch do #35
- **c2s:** portão de qualidade: hygiene verde (fmt + clippy sem warnings) (ref #35 - ph8)
- **bench:** bancada conteinerizada nesta VM — runtime rootless na home, servidores como imagens descartáveis (closes #39)' (#44) from chore/39-bancada-conteinerizada-nesta-vm-runtime-rootless-na-home-servidores-como-imagens-descarta into main
- chore(bench): bancada conteinerizada entregue: runtime na home, servidores como imagens, placar idêntico (closes #39 - ph9)
- **bench:** portão de qualidade: hygiene verde no head (ref #39 - ph8)
- **bench:** bancada conteinerizada: runtime rootless na home, Prosody e Burburinho como imagens descartáveis (ref #39 - ph5)
- **aceite:** rodada Sereno/Cochicho — o aceite do par (closes #14)' (#43) from test/14-rodada-sereno-cochicho-contra-servidores-descarta into main
- **aceite:** hygiene: formatação do aceite do par (ref #14 - ph8)
- **sereno:** Sereno como sistema sob teste — harness e sonda do bouncer (closes #13)' (#42) from feat/13-sereno-como-sistema-sob-teste-harness-descarta into main
- **bench:** desenho da bancada conteinerizada: runtime na home, Prosody e Burburinho como imagens, rede loopback preservada (ref #39 - ph3)
- **clientes:** Cochicho como cliente c2s sob teste (closes #12)' (#41) from feat/12-cochicho-como-cliente-c2s-sob-teste-contra-a-matriz-descarta into main
- merge da main (conserto do #21) na branch do #12
- **servidores:** conserto da subida do Prosody — run_as_root e prazo no ctl (closes #21)' (#40) from fix/21-subida-do-prosody-nao-depender-da-espera-interna-do-prosodyctl into main
- **c2s:** remedição da célula C7 pós-correção do burburinho#68 (closes #37)' (#38) from test/37-remedicao-da-celula-c7-contra-a-main-do-burburinho-po into main
- **c7:** portão de qualidade: hygiene verde, ressalva de contenção ampliada registrada (ref #37 - ph8)
- **muc:** trilha MUC (salas) na matriz (closes #27)' (#36) from test/27-trilha-muc-salas-na-matriz-funcoes-do-degrau-4-contra-burburinho-descarta into main
- **muc:** portão de qualidade: hygiene verde, ressalva do C5 registrada (ref #27 - ph8)
- **xeps:** trilhas das ProtoXEPs/XEPs como cenários da matriz (closes #24)' (#34) from test/24-trilhas-das-protoxeps-e-xeps-como-cenarios-da-matriz into main
- **xeps:** portão de qualidade verde no head (ref #24 - ph8)
- **runner:** matriz consolidada de resultados entre rodadas (closes #23)' (#33) from feat/23-matriz-consolidada-de-resultados-entre-rodadas into main
- **spec:** trilhas e matriz de resultados — adendo à SPEC-001 (closes #22)' (#32) from docs/22-trilhas-e-matriz-de-resultados-adendo-a-spec-001 into main
- **spec:** hygiene verde e CHANGELOG do adendo (ref #22 - ph8)
- **aceite:** rodada inaugural — federação SUT×SUT Prosody × Burburinho (closes #11)' (#31) from test/11-rodada-inaugural-c2s-burburinho-e-prosody-s2s-burburinho-prosody into main
- **runner:** runner de comando único + pacote de auditoria em matriz (closes #10)' (#29) from feat/10-runner-de-comando-unico-pacote-de-auditoria-por-rodada into main
- hygiene: fmt e clippy limpos, CHANGELOG do runner (ref #10 - ph8)
- **servidores:** Burburinho como sistema sob teste — harness + driver (closes #9)' (#26) from feat/9-burburinho-como-sistema-sob-teste-harness-driver into main
- hygiene do harness do Burburinho: changelog, formato e clippy da consulta de disco do peer (ref #9 - ph8)
- **servidores:** harness descartável do Prosody + driver (closes #6)' (#20) from feat/6-harness-descartavel-do-prosody-driver into main
- hygiene da retomada: changelog do harness do Prosody e formato do teste de discriminacao (ref #6 - ph8)
- **agente:** peer s2s roteirizado — EXTERNAL, dialback e certificado estilo Let's Encrypt (ticket #4)' (#19) from feat/4-peer-s2s-roteirizado-external-dialback-e-certificado-estilo-let-s-encrypt into main
- **agente:** agente validador c2s em Rust — estágio P (ticket #3)' (#18) from feat/3-agente-validador-c2s-em-rust-estagio-p into main
- **drivers:** contrato único de driver, driver falso e suíte de contrato (closes #5)' (#17) from feat/5-contrato-unico-de-driver-driver-falso-e-suite-de-contrato into main
- **spec:** SPEC-001 — especificação permanente do instrumento E2E de XMPP (closes #2)' (#16) from docs/2-spec-001-especificacao-permanente-do-instrumento-e2e-de-xmpp into main
- **init:** Dia Zero — nascimento do e2e_xmpp_federation (closes #1)' (#15) from chore/1-dia-zero-do-e2e-xmpp-federation into main
- Dia Zero do e2e_xmpp_federation concluído (closes #1 - ph9)
- **init:** esqueleto Rust, site e CI da forja (ref #1 - ph5)
- **init:** anatomia essencial do Dia Zero (ref #1 - ph3)

## [Unreleased]

### Added
- Medição MUC4–MUC8 contra o degrau 4 completo do
  Burburinho (ticket #56): a trilha
  `c2s:burburinho-muc` passa a medir no commit
  `f9d22e2f30cd98affda679b48dea41b2ef3e093d` (degrau
  inteiro, aceite burburinho#80 fechado) e as cinco
  células que estrearam `aguardando SUT` viram
  medição no fio — mensagem de grupo com reflexão e
  histórico, moderação e papéis, convites mediado e
  direto com recusa, arquivo de sala via MAM e
  occupant-id estável. Trilha 8/8 em `passa` na
  rodada `2026-12-27-muc-degrau4`, sem divergência
  medida. Métodos novos de MUC no agente validador
  e registro em `docs/muc.md`.
- Fechamento da dívida de mutação do #8 (ticket
  #48): `src/openfire.rs` avaliado nas linhas de
  unidade e lenta (161 mutantes: 136 pegos, 22
  inviáveis, 3 nomeados — o prazo de espera das
  portas e dois equivalentes provados em
  `campos_input`/`deschuncar`), com unidade nova
  pras fronteiras do cliente HTTP mínimo; e a
  família `autenticar`/`autenticar_plain` do agente
  verificada à mão contra as trilhas do Prosody
  (SCRAM) e do Openfire (PLAIN) — 6 mortos, 1
  nomeado (a guarda de `conferir_sucesso`). Os dois
  mutantes de `uso`/`main` do runner estavam
  cobertos pela avaliação integral do #28.
  Resultado permanente em `docs/openfire.md`.
- Fechamento da dívida de mutação do #7 (ticket
  #46): `src/ejabberd.rs` avaliado nas linhas de
  unidade e lenta (62 mutantes: 46 pegos, 13
  inviáveis, 3 nomeados — a conferência de imagem
  pulada, a quinta porta do sorteio e a igualdade
  do prazo de espera), com unidade nova no arquivo
  (pem, porta, logs); e `src/rodada/mod.rs` nas
  linhas rápidas (57: 48 pegos, 9 inviáveis, 0
  nomeados), com a primeira suíte de unidade do
  arquivo. As fatias de roteiro do diff do #7
  estavam cobertas pela avaliação integral do #28.
  Resultado permanente em `docs/ejabberd.md`.
- Fechamento da dívida de mutação do #10 (ticket
  #28): 204 mutantes avaliados nas quatro fatias
  que faltavam — `rodada/contrato.rs` (26: 23 pegos,
  3 inviáveis, 0 escapados, com dublês de um defeito
  só dirigindo `executar_contrato` e a régua de
  repetição do disco sob três dublês), `bin/runner.rs`
  (94: 88 pegos, 4 detectados por não-terminação e
  2 equivalentes provados no ramo inalcançável de
  `de_epoch`, extraída pura de `hoje_e_id` com datas
  discriminantes achadas por varredura), e os
  roteiros `rodada/c2s.rs` (58) e `rodada/s2s.rs`
  (26) nas linhas lenta e de unidade — com os
  escapados restantes nomeados um a um em
  `docs/runner.md` (guardas de repetição do
  handshake do burburinho#65, prosa de evidência, o
  `&&` do C8 e a prioridade do C7 no Openfire,
  provada insensível à mão). Medida de ambiente
  registrada: a linha lenta de mutação roda com
  `TMPDIR` em tmpfs dedicado, porque o diretório de
  instância sobre o overlay reprova o C5 na linha
  de base.
- Fechamento da dívida de mutação do #9 (ticket
  #25): os 73 mutantes do `src/burburinho.rs`
  atual avaliados nas linhas rápida (unidade nova
  no arquivo, com o sorteio de portas extraído pra
  `sortear_portas()`) e lenta (a rodada real do
  driver em três shards) — 57 pegos, 11 inviáveis
  e 5 escapados nomeados um a um no laudo (guarda
  de build em cache frio, quinta porta do sorteio,
  repetição por trava do `user add` e o par do
  prazo de espera das portas). Suíte completa
  verde na mesma janela.
- Fechamento da dívida de mutação do #11 (ticket
  #30): suíte de unidade do respondedor DNS com
  sondas de fio byte a byte e ciclo de vida por UDP
  cru, testes de tabela de `srv_de`/`srv_direto_de`
  e, na federação, a guarda de repetição do login,
  o predicado de caminho dos logs e o combinador
  de provas como funções nomeadas com roteiros e
  tabela-verdade. Placar medido: dns.rs 43/49
  pegos (4 escapados equivalentes provados, 2
  inviáveis); diff da federação 8/14 pegos, com a
  guarda morta à mão e 3 escapados nomeados no
  laudo (retornos de `caminho_dos_logs` e o braço
  de sucesso de `encerrar`).
- Harness descartável do Openfire (ticket #8): o
  Openfire 5.1.2 pinado (artefato oficial da Ignite
  Realtime, sha256 registrado) virou o quarto
  servidor da bancada, como imagem descartável por
  provisionamento no molde do ticket #39, com
  driver próprio (`src/openfire.rs`), suíte de
  contrato, rodada c2s (C1–C8) e rodada s2s
  EXTERNAL no pacote
  `docs/sessions/2026-12-26-openfire-estreia/` e as
  colunas dele na matriz consolidada. O setup é o
  assistente web dirigido por HTTP e as contas
  nascem pelo console; como o 5.1.2 não anuncia
  SCRAM-SHA-256, o agente ganhou PLAIN sobre TLS
  (só quando o SCRAM forte não é anunciado).
  Medidos e registrados: MAM não está no artefato
  (C6 declarado) e o carbon received não é gerado
  pra mensagem ao JID bare (C7 divergência nomeada
  com controle positivo). O restante da mutação do
  fluxo do driver ficou nomeado no ticket #48.
- Harness descartável do ejabberd (ticket #7): o
  ejabberd 23.10-1 pinado virou o terceiro servidor
  da bancada, como imagem descartável por
  provisionamento no molde do ticket #39, com
  driver próprio (`src/ejabberd.rs`), suíte de
  contrato, rodada c2s (C1–C8) e rodada s2s
  EXTERNAL verdes no pacote
  `docs/sessions/2026-12-26-ejabberd-estreia/` e as
  linhas dele atualizadas na matriz consolidada.
  A validação achou e corrigiu três prazos da
  bancada (nenhum defeito do SUT): a espera de
  elemento do caminho do disco virou laço com
  prazo total de 15 s (antes morria na primeira
  janela de leitura de 50 ms), a espera das portas
  do ejabberd subiu pra 300 s e a espera da entrega
  federada na rodada s2s dele pra 30 s. O restante
  da mutação do fluxo do driver ficou nomeado no
  ticket #46.
- Bancada conteinerizada (ticket #39): os servidores
  da bancada viraram contêineres descartáveis por
  provisionamento, sobre um podman rootless instalado
  inteiramente na home (`~/.local/podman-*/`, storage
  em `~/.local/share/containers/`). O Prosody pinado
  0.12.4-1build3 é a imagem
  `localhost/e2e-prosody:0.12.4-1build3` (versão como
  rótulo conferido no provisionar) e o Burburinho é a
  imagem `localhost/e2e-burburinho:<commit>` do
  artefato; operações internas rodam em contêiner
  descartável irmão (o ambiente recusa `setns`).
  Receitas em `scripts/instalar-conteineres-persistente.sh`
  e `scripts/construir-imagens-bancada.sh`, prova em
  `scripts/verificar-bancada-conteineres.sh`, desenho
  e limites medidos do ambiente em
  `docs/conteineres.md`. A rodada de aceite repetiu o
  placar pré-migração nas 106 células (pacotes
  `2026-12-26-pre-migracao` e `2026-12-26-pos-migracao`).
  A extração do Prosody pra home está aposentada no
  repo (driver e receita antiga fora); a remoção
  física da árvore é o passo final pós-Tranche 5.
- Régua de repetição registrada (ticket #35): a
  SPEC-001 ganha a regra permanente de contenção
  (teto de 5 tentativas, repetição só da falha de
  prazo nomeada, asserção intacta, tentativas na
  evidência, esgotamento como falha visível), e ela
  passa a valer pros dois membros medidos da
  família de prazos fixos: o passo C5 das trilhas
  c2s do Prosody e do Burburinho (cada tentativa
  refaz o passo inteiro e cobra a entrega do corpo
  daquela tentativa) e a consulta de disco da suíte
  de contrato e da trilha de contrato (só o erro de
  leitura `Timeout` repete). Rodada publicada no
  pacote `2026-12-26-c5-regua`.
- Remedição da célula C7 (ticket #37): a guarda do
  passo C7 passou a medir a forma da entrega
  (`esperar_entrega_bare` no agente) em vez de travar
  a forma divergente do burburinho#68; contra a main
  do Burburinho pós-correção (3d34b61), a célula vira
  `passa` no pacote `2026-12-26-remedicao-c7`, com a
  divergência inaugural preservada no histórico da
  matriz. A sincronização do passo ganhou a barreira
  de iq na sessão do tablet (corrida medida).
- Trilha MUC na matriz (ticket #27): a trilha
  `c2s:burburinho-muc` mede MUC1 (descoberta), MUC2
  (entrar/sair/presença) e MUC3 (persistência e
  configuração) contra o Burburinho descartável no
  commit do degrau 4 (c2f3d02, via a sobreposição do
  driver, sem mexer no pino das outras trilhas);
  MUC4–MUC8 estreiam `aguardando SUT` com gate nos
  burburinho#75–#79. Cadastro em `docs/muc.md`,
  estreia no pacote `2026-12-26-muc-burburinho`.
- Trilhas de ProtoXEPs como cenários da matriz
  (ticket #24): o cadastro de `docs/xeps.md` vira
  dado do instrumento (`src/rodada/censo.rs`) nas
  trilhas `c2s:burburinho-protoxeps` e
  `c2s:cochicho-protoxeps` — 19 linhas do servidor
  em `sem implementação` (burburinho#43–#49) e 19 do
  cliente em `aguardando SUT` (lauda#283–#287, gate
  no harness do #12), estreando na matriz pelo
  pacote `2026-12-26-censo-protoxeps`. O placar da
  rodada passou a listar as funções fora da
  coreografia canônica.
- Matriz consolidada viva (ticket #23): o runner
  regenera `docs/matriz-consolidada.md` a cada pacote
  novo em `docs/sessions/`, com visão atual e histórico
  sem reescrever placares antigos, e `Resultado` ganha
  os estados `sem implementação`, `aguardando SUT` e
  `não se aplica` do ADENDO-001. No mesmo ciclo, o
  Prosody pinado virou instalação persistente na home
  (`scripts/instalar-prosody-persistente.sh`), fora do
  alcance da restauração de pacotes da VM.
- Adendo de trilhas e matriz consolidada (ticket #22):
  o ADENDO-001 à SPEC-001 define a chave completa de
  uma trilha, os estados fechados de uma célula —
  incluindo `sem implementação` e `aguardando SUT`, sem
  transformar ausência em falha — e a consolidação em
  visão atual e histórico, sem reescrever placares ou
  pacotes antigos. O adendo também fixa as regras das
  linhas de XEP/ProtoXEP e os códigos `MUC1`–`MUC8`
  da família de salas.
- Rodada inaugural (ticket #11): as trilhas
  `s2s:federacao` e `s2s:federacao-le` põem Prosody e
  Burburinho pra federar entre si como sistemas sob
  teste, nos dois sentidos — disco (S1), mensagem com
  SASL EXTERNAL (S2), presença cruzada sem vazamento
  antes do aceite (S3) e a mesma federação com
  certificados estilo Let's Encrypt dos dois lados
  (S4). O DNS da rodada é compartilhado
  (`src/dns.rs`): uma tabela e um respondedor pros
  dois SUTs; o Prosody, cujo resolvedor libunbound
  sintetiza NXDOMAIN pros TLDs de uso especial,
  recebe o SRV do remoto por `local-data` na config
  da instância e a federação anda pela via de TLS
  direto (a saída STARTTLS dele não manda SNI). O
  pacote da rodada inaugural está em
  `docs/sessions/2026-12-25-inaugural/` — matriz
  completa, única célula fora do "passa" é o C7 do
  Burburinho como divergência nomeada
  (burburinho#68).
- Runner de comando único e pacote de auditoria em
  matriz (ticket #10): o binário `runner` seleciona as
  trilhas (`--trilha`), roda a rodada inteira contra
  servidores descartáveis, para na primeira falha
  desmontando tudo, e deixa o pacote em
  `docs/sessions/<data>-<id>/` — `placar.md` com a
  matriz trilhas × funções (cada célula marcada por via
  c2s/s2s/contrato e resultado: passa, falha,
  divergência nomeada com ticket, não suportado, não
  executado), `transcript.md` e `artifacts/` por trilha.
  A coreografia virou biblioteca (`src/rodada/`): as
  trilhas de contrato, c2s e s2s são roteiros que os
  testes dos drivers e o binário executam igual. É o
  formato em que as trilhas seguintes (matriz de
  servidores, XEPs) entram, nos moldes do e2e de
  ActivityPub.
- Harness descartável do Burburinho (ticket #9): o primeiro
  sistema sob teste da casa em `src/burburinho.rs` — binário
  construído do commit pinado no driver e registrado na
  rodada, confiança na CA da bancada por `SSL_CERT_FILE`,
  DNS de bancada em namespace de montagem; suíte de
  contrato, rodada c2s (C1–C8) e rodada s2s (EXTERNAL,
  certificado estilo Let's Encrypt e dialback) verdes
  contra a instância descartável. Três achados medidos
  viraram tickets no repo dele: burburinho#65 (handshake
  STARTTLS da 5222 com teto de 100 ms), burburinho#67
  (disco sem `from`) e burburinho#68 (cópia `received`
  de carbons no caminho de JID bare) — os dois últimos
  entram nos testes como divergência nomeada com guarda.
  Correções de bancada no mesmo ticket: a consulta de
  disco do peer agora espera a resposta na via contrária
  (stream s2s é unidirecional) e o passo C8 lê a segunda
  stanza antes de confirmar só a primeira.
- Harness descartável do Prosody (ticket #6): o primeiro
  servidor real do estágio R em `src/prosody.rs` — Prosody
  0.12.4 pinado (pacote 0.12.4-1build3, conferido a cada
  provisionamento), configurado do zero pela bancada com
  federação segura, contas de bancada e driver conforme o
  contrato; rodada c2s (C1–C8) e rodada s2s por SASL
  EXTERNAL verdes contra a instância descartável, com
  desmontagem provada, e a presença com prioridade do
  agente discriminada por uma terceira conta observadora.
- Peer s2s roteirizado (ticket #4): a outra ponta da
  federação em `src/peer/` — STARTTLS e Direct TLS, SASL
  EXTERNAL com verificador que aceita EKU serverAuth
  (regressão do burburinho#50), dialback XEP-0220 nos
  quatro papéis, certificados por cenário (Completo,
  EstiloLetsEncrypt, NaoConfiavel), caminho de
  autenticação registrado sem maquiagem e erros de
  federação nomeados.
- Agente validador c2s (ticket #3): o cliente XMPP cru do
  estágio P em `src/agente/` — leitor de XML próprio,
  SCRAM-SHA-256, STARTTLS e Direct TLS contra a CA da
  bancada, coreografia C1–C8 com erros nomeados por passo,
  MAM, carbons e SM (XEP-0198) com retomada; servidor falso
  roteirizado em processo pros testes.
- Contrato de driver (ticket #5): a trait `Driver` da SPEC-001
  em `src/driver.rs` (tipos, oito erros nomeados, máquina de
  estados), o `DriverFalso` de referência em memória
  (`src/falso.rs`) e a suíte de contrato com oito itens
  nomeados (`src/contrato.rs`), provada nos dois sentidos —
  o falso passa inteira e drivers defeituosos reprovam no
  item certo. Desenho em `docs/drivers.md`.
- SPEC-001 (ticket #2): especificação permanente do instrumento
  E2E de XMPP em `docs/spec/SPEC-001-protocolo-e2e-xmpp.md` —
  estágios P e R, contrato de driver, coreografia numerada
  c2s (C1–C8) e s2s (S1–S7), princípio descartável com CA de
  bancada e certificado estilo Let's Encrypt, proibição de
  sparring e pacote de auditoria por rodada. README aponta
  pra spec como desenho vigente.
- Inicialização do repositório em conformidade com a norma GOST v3.
- Dia Zero (ticket #1): anatomia essencial com o perfil Lilya 2.5.0
  (rust, GPL-3.0), README com o desenho v2 do instrumento E2E de
  XMPP (sem sparring, servidores descartáveis, c2s e s2s, matriz
  Prosody/ejabberd/Openfire/Burburinho com Sereno e Cochicho na
  onda 1) e o plano ticketado nos tickets #2 a #14.
