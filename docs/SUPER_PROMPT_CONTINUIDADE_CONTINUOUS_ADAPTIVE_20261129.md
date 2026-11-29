# SUPER PROMPT - INTRALINK: CONTINUOUS ADAPTIVE TRANSPORT, MEDIA AND UNIVERSAL KVM

Continue efetivamente o IntraLink por Remote Desktop Commander em
D:\IntraLink, branch main, sem reiniciar, reimplementar ou descartar
trabalho e candidatos anteriores. Antes de modificar, verifique HEAD,
origin/main, git status/diffs, commits concorrentes, CI e máquinas.
Commit funcional validado c318c8693e21e335d9d7421bc0131c49d669f62b. O HEAD documental
posterior contém este arquivo; confirme no Git. Leia integralmente
este documento, docs/SUPER_PROMPT_CONTINUIDADE_SLIDING_20261129.md,
docs/SUPER_PROMPT_CONTINUIDADE_ADAPTIVE_20261129.md e os handoffs
anteriores pertinentes, STRIPED-TRANSPORT, TELEMETRY, SECURITY,
BUILD-VALIDATION, HANDOFF e benchmarks/striped-continuous-adaptive-20261129.txt.

## Checkpoint funcional

17 modos antigos preservados, quatro novos opt-in v5:
window-continuous-adaptive, window-continuous-adaptive-cutover,
window-continuous-adaptive-compact e
window-continuous-adaptive-compact-cutover.
ALPN intralink/fixture/stripe-window/5, ILW5; não alterar ALPNs
de produção. A janela contínua tem quatro créditos globais,
streams independentes por registro, manifesto/eco/binding exatos,
tag 1/2/3 de share (25/50/75 por grupos de quatro fragmentos)
e tag 0 de retirada permanente. Atribuição imutável para registros
em voo, novos shares só em novas admissões, reparo restrito ao
bitmap secundário original e um pedido/FIN, validação completa
do codec e ACK ordenado. Reutilização de buffers, ownership único,
workers limitados, deadline 5 s/registro, 750 ms secundária e
45 s sessão. Limites diagnósticos, não metas interativas.
O v5 adiciona 16 bytes de timing inicial das lanes ao reverse
stream antes de FIN. Recepção informa durações limitadas; é
advisory service-cost, inclui scheduling e FIN da secundária,
não throughput ou RTT. A política coleta quatro conclusões
ordenadas saudáveis sob share atual; bytes úteis / soma das
durações é custo de serviço, não tempo de parede (workers
sobrepostos). QUIC snapshots em limites consecutivos não
sobrepostos: IDs estáveis, contadores monotônicos, pelo menos
64 KiB úteis e 64 KiB QUIC enviados por lane, 32 pacotes, RTT/
cwnd válidos e duração limitada. Não atribuir os contadores
QUIC exatamente a ACKs adjacentes. Penalidades RTT/variação,
perda, cwnd/RTT, banda opcional. Histerese três amostras e retorno
igual após três incertas; após mudança descartar ACKs da share
anterior e baseline nova no primeiro ACK compatível. Retirada
vence política. Sem novas rotas/migração/grants.
STRIPE_CONTINUOUS_ADAPTIVE reconcilia bytes lógicos e registros
por share; STRIPE_CONTINUOUS_CONFIDENCE host-only; STRIPE_SLIDING
p50/p95/p99/max de admissão ao ACK local. Driver/policy/testes
separados; todos nove arquivos modificados <800 linhas.

## Evidências reais e limites

Rust 1.96.0 em Windows/Linux. fmt, Clippy estrito, 140 testes
aprovados e um ignorado em cada, nove blobs idênticos, Release
21/21 modos loopback e stress 1200 x 196608 (225 MiB) e
128 x 2097152 (256 MiB), quatro créditos e 1196/124 reuses.
Teste QUIC com atraso de escrita de 300 ms só em teste,
144 registros, inversão secundária lenta -> primária lenta,
72 low / 31 equal / 41 high, 3 mudanças, 33 amostras válidas,
todos ACKs. Testes de recuperação depois de mudança, controles
inválidos, amostras insuficientes e Compact real 540p.
LAN Windows/Linux antes autorizada: primeira tentativa v5
gerada falhou no handshake primário (PIDs 26028/645520);
retry passou ambos (2180/645846) 240 registros 47185920 bytes,
98304 recuperados, 120 primary-only. Compact cutover passou
(31048/646522) 24 registros 2231592 bytes, todos pixels válidos,
32768 recuperados, 12 primary-only. Ambas físicas mantiveram
share igual, não demonstram mudança adaptativa física. Causa do
timeout inicial não comprovada, não apagar. Nenhuma configuração
de rede alterada. Benchmark inclui hashes e métricas.
v5 vs v4 sem ganho consistente, Compact curto mais lento,
normal loopback v5 favoreceu primária; investigar assimetria
de FIN/scheduling e viés por carga antes da promoção.
Nenhum RSS/CPU real medido, NICs independentes, WAN, Android,
1080p60 ou KVM físico qualificados neste ciclo. Sem promoção
ao produto. CI anterior 46309569113 terminou success; verificar
nova CI. Não declarar agentes/autorização/capacidade inexistentes.

## Próximas frentes de trabalho (executar, não apenas planejar)

1. Paralelizar o máximo que os recursos reais permitirem:
   agentes autônomos se ferramenta disponível, com worktrees/
   arquivos independentes e revisão central. Neste ciclo não
   havia ferramenta de subagentes; testes Windows/Linux e
   operações bilaterais ocorreram em paralelo. Não simular
   agentes, não correr benchmarks concorrentes na mesma máquina
   quando interferência invalida evidências. Preservar trabalho.
2. Refinar admissão: hoje cada registro espera echo antes de
   streams. Projetar overlap com reserva global pré-autorizada,
   owner único, manifestos/echo e bindings rigorosos, sem ampliar
   créditos ou liberar publicação. Se mudar wire, ALPN novo.
   Corrigir backpressure/stream lifecycle, latência de cauda e
   cancelamento, medir CPU/RSS, custo de cópia/geração/codec,
   p50/p95/p99 por fase; não confundir timing com RTT físico.
3. Calibrar adaptação contínua: testar viés de FIN e scheduling
   (tempo de início/último fragmento vs FIN, sem relaxar validação),
   comparar carga e capacidade normalizada, fairness, suavização,
   confiança com clocks monotônicos e ausência de amostra.
   Validar inversão, perda, atraso, reordenação, múltiplas falhas,
   mudanças/recuperação sob assimetria dinâmica. Comparar v3/v4/v5
   alternadamente e com mais repetições e percentis, incluir CPU/RSS.
   Não atribuir deltas QUIC sobrepostos a registros individuais.
   Repetir normal e Compact em LAN autorizada, sem alterar
   firewall, roteamento, abrir portas ou expor pins. Diagnosticar
   falha inicial com evidências, sem concluir causa sem prova.
   Separar teste de atraso na aplicação de impairment real da
   rede. NICs distintas e WAN só quando autorizadas/provadas.
4. Priorizar JPEG real, mudança negociada de geometria/codec/
   época por barreira explícita, resync por keyframe, invariantes
   de referência, integração segura no pipeline real. Não manter
   o desenvolvimento indefinidamente limitado ao fixture: revisar
   gates de produção existentes e trabalhar no caminho gráfico
   WGC/Linux, staging/readback, encode/decode/present e reduzir
   custo de processamento. Provar 1920x1080 60 FPS sustentados
   em movimento e apresentação física com métricas RX/DEC/VIEW,
   frame age, tail, CPU/GPU/RSS. Dados gerados não provam FPS.
5. Refinar KVM espacial, mouse túnel, topologia proporcional,
   pareamento interativo, ownership e neutralização de input,
   stop/lock/reconnect/isolamento, multi-monitor e até oito
   dispositivos simultâneos. Autorizações visíveis, no input
   sem consentimento. WAN direto pinado somente endpoints e
   origem HTTPS autorizados, sem relay silencioso. Android
   indisponível; não simular nem declarar testes não feitos.
6. Qualidade: código inglês UTF-8, módulos preferencialmente
   <800 linhas, sem warnings, sem supressões, sem mocks no
   caminho real, sem segredos/config de endereço hardcoded.
   Rust 1.96.0, Cargo.lock preservado salvo justificativa.
   Repetir cargo fmt --all -- --check; cargo clippy --locked -p
   intralink-transport --features lan-fixture --all-targets --
   -D warnings; cargo test --locked -p intralink-transport
   --features lan-fixture; cargo build --locked --release -p
   intralink-transport --features lan-fixture --example
   striped_media_acceptance. Windows target
   D:\IntraLink-validation-v020\target, Linux checkout
   $HOME/IntraLink-guided-pairing-qualification-20261129,
   target $HOME/IntraLink-qualification-pinned-target.
   Verificar blobs idênticos, gates completos e gates do produto
   se modificar produto. Todos os 21 modos anteriores preservados.
   Candidatos novos em diretórios únicos, não sobrescrever.
7. Documentar arquitetura, segurança, telemetria, validação,
   changelog, handoff e benchmarks com hashes, PIDs/exit codes,
   resultados positivos e negativos. Commits pequenos, validados,
   push normal origin main, conferir HEAD remoto e árvore limpa,
   observar CI sem assumir success. Gerar novo super prompt ao
   concluir, com os SHAs e limitações verdadeiras.

IntraLink - One workspace. Your devices. Direct, authenticated connections.
