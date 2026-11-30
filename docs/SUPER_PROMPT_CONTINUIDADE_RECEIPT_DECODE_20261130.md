# MISSÃO — INTRALINK: CRÉDITOS ADAPTATIVOS E CODEC TEMPORAL

Continue efetivamente no repositório permanente D:\IntraLink, branch main,
via Remote Desktop Commander. Confirme HEAD local/remoto, status, CI,
processos, worktrees e dispositivos antes de editar. Preserve alterações
concorrentes, candidatos e evidências anteriores. Use o máximo de
subagentes autônomos realmente disponíveis, com fronteiras de trabalho
independentes; nesta sessão a ferramenta não existia. Foram utilizados
três dispositivos reais em paralelo, sem confundir comandos com agentes.

## Contexto obrigatório

Leia docs/HANDOFF.md, docs/TELEMETRY.md, docs/PARALLEL-MEDIA.md,
docs/WORKSPACE.md, docs/SECURITY.md, docs/BUILD-VALIDATION.md,
docs/ADAPTIVE-MEDIA.md, docs/STRIPED-TRANSPORT.md,
docs/SUPER_PROMPT_CONTINUIDADE_RETIRED_CANVAS_LAN_20261130.md,
benchmarks/desktop-receipt-decode-20261130.txt e relatórios anteriores.
Consulte revisão funcional e HEAD atual no relatório e no Git.

## Estado comprovado deste ciclo

- APIs explícitas serve_bound_view_observed e
  serve_bound_view_observed_with_waiter retornam Stats original mais
  HostMediaTelemetry após End bem-sucedido e drain completo. BoundHostPolicy
  mantém v13 cap8 e v14 cap1..8, mesmo binding/ALPN/autoridade.
  Receipts internos têm timestamp local no read do ACK apenas quando
  observado; ledger valida sequência antes de consumir observação.
  Monitor pendências <=8, bytes lógicos, últimos 512 samples por série,
  contagem/total/max de toda sessão, p50/p95/p99 da janela.
  Mede capture_wait, write, issue_to_ack_read, write_start_to_ack_read,
  ack_queue, credit_wait. QUIC RTT/contadores de caminho direto selecionado
  separados; mudanças/gaps/reset/anomalias explícitos, sem IP/identidade.
  Pump serial separado de desktop.rs; pipeline/legado continuam iguais.
- Quatro novos testes do transporte passaram em ambos OS, incluindo
  QUIC v13/v14 real, ACK atrasado, Repeat/NoUpdate e contabilidade.
  Nenhuma política adaptativa ainda; sem wire changes.
- Decoder restart rows reconhecido valida envelope, geometria, tabelas,
  marcadores e faixas antes de construir decoder completo. Cada faixa
  mantém bounded_jpeg RGB e extents; só publica após todas válidas.
  Formato não reconhecido ou orçamento insuficiente usa decoder completo.
  Removida cópia e preflight de JPEG inteiro na via split. Sem unsafe ou
  dependência nova. Testes exatos e falhas de marcador/truncamento/geometria.
- A/B real Release 1440 quadros, todos os pixels iguais. Windows p50
  visual 4,877->4,467ms; denso 7,418->7,356. Linux visual
  10,321->10,295; denso 25,271->25,260. Full header p50 mediano
  eliminado 75-157us. Ganho denso total pequeno, não alegar aceleração
  substancial de entropy. Terceiro Windows comparou pack direto por
  extend e stride fixo; RGB reutilizado não melhorou; candidatos
  rejeitados, produção manteve packing existente.
- LAN física autorizada Windows Wi-Fi .151 (precise) -> Linux Ethernet
  .152 e sentido inverso Linux Tokio -> Windows. UDP 45940/45941
  verificados, IDs efêmeros distintos por ALPN. 40 cenários, 2400
  quadros, 792627450 bytes lógicos reconciliados, 2400 ACKs, todos
  split, zero anomalias de timing nas execuções concluídas. Primeira
  tentativa pelo executável copiado a dist não conectou; retry no
  caminho original target já usado passou. Hipótese de admissão por
  caminho não provada; NÃO altere firewall/rede para mascarar falha.
- Medianas de dois cenários densos v14 cap8->2:
  A issue-to-ACK p95 298,192->122,783ms (~58,8% menor);
  B 363,705->118,912ms (~67,3%). Cap1 menor p95, mas perde throughput.
  RTT QUIC p50 A 34,325->25,354ms, B 27,281->21,941ms.
  ACK queue p95 A 53,795->0,008ms, B 69,519->0,146ms.
  Não confundir ACK read com RTT, packet arrival ou apresentação física.
  Não subtrair relógios de hosts diferentes. QUIC counters não são
  aplicação/perda independente. v13 default e cap8 mantidos.
- Cap2 denso LAN: Linux decoder stage p50 ~27,56ms + pack ~3,64ms;
  Windows ~9,05ms + pack ~1,62ms. Visual Linux decode ~6,81ms +
  pack ~4,83ms. Volume JPEG denso ~517kB/frame e goodput ~10MiB/s
  seguem gargalos. Não comprovado 1080p60 físico sustentado.
- CI anterior d0648ad (46326067788) passou. Fontes Rust 10 arquivos
  idênticas nas duas máquinas; Cargo.lock inalterado. Veja relatório
  para gates finais, builds, hashes, falhas e novos commits.

## Próximas prioridades executáveis

1. Implementar política local adaptativa opt-in do v14 sobre o limite
   aprovado (LocalCreditLimit), usando sinais REAIS do ledger e RTT
   selecionado, sem depender de timestamps remotos. Histerese,
   estabilização, amostras mínimas, limites por bytes e registros,
   evitar cap1 salvo evidência, não reduzir abaixo dos créditos já
   pendentes para aceitar novos dados; pausar admissão e drenar.
   Reutilize o ledger único, não converta ACK em autorização, não
   confunda cap deliberado com congestionamento ou degradação de
   qualidade. Preserve cap fixo default e opções explícitas.
   Teste primeiro cenários determinísticos, depois QUIC real com
   perturbação, decodificador lento, perda, mudança de perfil,
   prioridade background, ACK atrasado/inválido, End/cancel.
   Compare LAN A/B alternado mais longo, métricas p95/p99, FPS por
   segundo, bytes e fidelidade. Não promover por uma única amostra.
2. Medir e melhorar decode denso e packing RGB/u32. A tentativa
   extend/fixed stride geral falhou no RGB reutilizado: não repita
   sem hipótese. Investigue worker persistente com orçamento global,
   filas limitadas, join/cancel, sem cópias maiores ou starvation
   de oito workspaces; preserve bounded parser e falha atômica.
   Prefira medir inspeção/entropy/packing e comparar exatos pixels.
3. Diagnóstico bilateral Compact/Tiles/JPEG (v13) e JPEG v14:
   estático, alterações localizadas e denso, mesmas imagens, teto
   de qualidade, referências de pixels e métricas de bytes. Compare
   codecs temporais (H264/AV1, capacidades reais WGC/NVENC/VAAPI
   sem CUDA obrigatório), sempre com negociação versionada,
   keyframe/epoch, decoder containment, limites e testes adversariais.
   Não promover H264 diagnóstico v9 a produto sem gates.
4. Recuperação seletiva v15 em ALPN separado: uma autoridade global
   de bytes/créditos/seq, epoch/keyframe e resync, repair apenas
   range faltante, rejeitar replay/epochs antigas, bind, FIN, erro
   primário, cancelamento e perda de rota. Manter v14 fail-closed,
   sem downgrade. Isolamento por identidade/ALPN do diagnóstico
   não é prova de causa/solução geral do cache de rotas em produto.
5. Native 1200-record WGC staged+precise e pipeline real completo;
   1080p60 sustentado (piores segundos), CPU/RAM/GPU, fidelidade e
   apresentação. KVM espacial e mouse túnel, pareamento guiado,
   até oito dispositivos, stop/lock/suspend/reconnect, WAN apenas
   origem HTTPS confiável fornecida e consentimento explícito.
   Android ainda indisponível. Nunca injetar input ou capturar
   desktop pessoal sem autorização local. Não abrir firewall.
6. Gates Rust 1.96.0 locked, fmt, Clippy -D warnings, core,
   transport lan-fixture, striped_fixture serial, app Windows
   wgc-preview,jpeg-parallel,resource-monitor,input-preview e Linux
   desktop-preview,jpeg-parallel,resource-monitor,input-x11-preview.
   Clippy scalar --no-default-features --features desktop-preview.
   Linux sysroot existente ~/IntraLink-qualification-sysroot-20261128/env.sh
   ANTES do CARGO_TARGET_DIR. Xvfb isolado -noreset -nolisten tcp,
   XDG_SESSION_TYPE=x11 INTRALINK_X11_TEST_DISPLAY="$DISPLAY".
   Testes nativos stop orders e Release benchmarks. Não sobrescrever
   binários anteriores; preserve lockfile, UTF-8, código em inglês,
   módulos <800 linhas, zero warnings. Documentar falhas e limites,
   commits validados, push normal, conferir origin/main e CI.
7. Atualizar HANDOFF, relatório de benchmarks e novo super prompt
   autocontido ao concluir. Não declarar release público qualificado
   sem gates físicos, segurança, assinatura e consentimento.

IntraLink — One workspace. Your devices. Direct, authenticated connections.

## Fechamento desta rodada
Commit funcional 14c4508c3accbe41d7dbaa3ed658431363cfda80. 991 testes regulares e dois nativos passaram. Release 0.22.0 Windows/Linux e CLI gates passaram; ldd Linux sem dependencias ausentes. Candidatos em receipt-decode-qualification-20261130. Consulte hashes e logs em benchmarks/desktop-receipt-decode-20261130.txt. Confirmar HEAD remoto e CI antes de editar; preservar worktrees anteriores.
