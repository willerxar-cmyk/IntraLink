# MISSÃO — INTRALINK: CODECS TEMPORAIS E QUALIFICAÇÃO ADAPTATIVA

Continue efetivamente em D:\IntraLink, branch main, via Remote Desktop
Commander. Verifique HEAD, origin/main, estado real do repositório,
CI, dispositivos, processos, locks e documentação. Preserve todos os
trabalhos concorrentes e os candidatos anteriores. Não reinicie nem
reimplemente funcionalidades qualificadas. Distribua o máximo de
tarefas independentes entre subagentes autônomos realmente disponíveis;
não confunda comandos paralelos com agentes. Nesta rodada não havia
ferramenta de subagentes, mas três computadores foram utilizados.

## Contexto obrigatório

Leia docs/HANDOFF.md, docs/PARALLEL-MEDIA.md, docs/TELEMETRY.md,
docs/SECURITY.md, docs/WORKSPACE.md, docs/BUILD-VALIDATION.md,
docs/ADAPTIVE-MEDIA.md, docs/STRIPED-TRANSPORT.md,
docs/SUPER_PROMPT_CONTINUIDADE_RECEIPT_DECODE_20261130.md e
benchmarks/desktop-adaptive-credit-20261130.txt.
Confirme a revisão funcional e o HEAD remoto registrados no relatório.

## Implementação atual

- CLIENT direct v14 bound JPEG Windows/X11 aceita opção experimental
  --adaptive-media-window com --parallel-media --bound-display --codec jpeg.
  --media-window N define o teto aprovado 2..8 para adaptativo; fixo
  mantém 1..8 e default anterior. Windows pode combinar --precise-pacing.
  Revisão local explicita a opção; modo roteado/guided/v13 não muda.
- Ledger CreditWindow único, teto imutável e ACK ordenado. Controller
  apenas restringe admissão; se reduzir abaixo dos pendentes, drena
  normalmente antes de novo capture request. Reserva MAX_FRAME_BYTES
  (2MiB) antes da demanda contra min(approved,4)*2MiB, até 8MiB
  de payload lógico; não é RSS. Não descarta frames ou deltas.
- Inicia 2, p90 do ACK age (first write -> read) menos RTT QUIC
  selecionado como heurística, não medição de fila. Epoch 16 amostras
  changed foreground, duas consecutivas favoráveis/desfavoráveis para
  ajustar 1 crédito. Grow requer pelo menos quatro esperas limitadas
  por registros (não bytes), total >=2 períodos, p90 excess <=2
  períodos, sem RTT inflation. Shrink se excess > max(4 períodos,
  RTT+2 períodos) ou inflação RTT > min RTT + max(min RTT/2,
  período). Cap 2 mínimo. Path change/loss, background restauram 2;
  missing/invalid sample e controls limpam confiança; old cap
  settle; End freeze. Sem aumento de autoridade, campos wire ou
  adaptação artificial da qualidade por throttling. Existing encode
  pressure independente. Não promover default sem mais evidências.
- BoundHostPolicy preview agora exige adaptive bool; fixed=false.
  HostMediaTelemetry.adaptive optional contém summary de caps,
  byte ceiling, increases/decreases, path/background resets,
  epochs/samples. Production usa mesma política e descarta relatório
  final; integração visual de métricas live ainda pendente.
- LAN diagnostic INTRALINK_LAN_ADAPTIVE_COMPARISON=1 nos dois peers,
  public cards vinculam essa escolha. 180 registros por caso,
  2 workloads, 2 repetições reversas, fixed8, fixed2, adaptive8
  todos v14, 12 casos / 2160 registros por direção. Usar a rota
  privada autorizada anterior e executáveis nos paths originais
  de target, nunca alterar firewall para qualificar. Identidades
  efêmeras separadas por ALPN; arquivos ready/peer novos e verificados
  atomicamente sem chaves privadas. Ver resultados reais no relatório.
- CI anterior 46329257109: 15 jobs passaram, desktop-preview Windows
  runner perdeu comunicação durante testes; log indisponível.
  Não afirmar erro de código nem CI verde. Veja teste scalar local
  e a nova execução no relatório.
- Android ainda indisponível. Sem captura pessoal, input injection,
  firewall, grants ou WAN não autorizados; sem alegação de 60 FPS
  sustentado físico.

## Prioridades seguintes

1. Compare Compact/Tiles/JPEG v13 e JPEG v14 em LAN autorizada:
   workload estático, movimento localizado, denso; compare bytes,
   fidelidade por pixel ou referência tolerada documentada, decode,
   ACK p95/p99, RTT, CPU/GPU/RSS e piores segundos. A carga JPEG
   densa (~517kB/registro) continua limitando a rede; priorize
   representação temporal eficiente em vez de só abrir streams.
   Investigue H264 hardware/CPU e capacidades reais NVENC/VAAPI,
   sem CUDA obrigatório; codec v9 diagnóstico NÃO é produto.
   Negociação explícita versionada, keyframe/epoch, bounds,
   decoder containment, failure atomicity, stop e testes adversariais.
2. Refine o controlador adaptativo usando medidas reais; compare
   mesmas cargas e pacing em amostras longas, com perturbações
   controladas e sem alterar rede/firewall. Evite overfitting e
   crescimento inútil; testar perda de caminho, alta latência,
   receiver lento, background e tráfego interativo. Manter default
   fixo até prova de benefício. Reportar mudanças efetivamente
   observadas; se ficar no piso, não alegar ajustes dinâmicos em LAN.
   Expor telemetria live de forma bounded, sem content/identidade.
3. Otimize decode entropy e conversão RGB/u32, medindo real CPU;
   tentativa anterior extend/fixed stride no RGB reutilizado não
   trouxe ganho. Workers persistentes só com orçamento global,
   bounded queues, join/cancel e pixel fidelity; não starvation
   de 8 workspaces. Preservar cache de superfície aposentada.
4. Recuperação/resync v15 em ALPN separado, epoch/keyframe,
   sequência/bytes/créditos globais, repair apenas range faltante,
   replay/stale epoch, binding, FIN, timeout, primary loss,
   cancellation, fail closed; sem fallback silencioso. Não modificar
   os ALPNs e grants atuais. Não assumir causa geral do problema
   de cache de rotas do fixture isolado.
5. Qualificação native capture/encode/transport/decode/presentation
   WGC gerada 1200 registros staged+precise; Xvfb isolado; KVM físico
   com consentimento explícito. Mouse tunnel, espacial, pareamento
   guiado, até oito dispositivos, stop/lock/suspend/reconnect.
   WAN só origem HTTPS confiável fornecida; Android aguardando.
6. Gates Rust1.96 locked, fmt, Clippy -D warnings, core,
   transport lan-fixture (striped_fixture serial), app Windows
   wgc-preview,jpeg-parallel,resource-monitor,input-preview,
   Linux desktop-preview,jpeg-parallel,resource-monitor,input-x11-preview,
   e scalar desktop-preview. Linux source
   ~/IntraLink-qualification-sysroot-20261128/env.sh antes de export
   CARGO_TARGET_DIR. Worktree nova por rodada. Xvfb -noreset -nolisten
   tcp, XDG_SESSION_TYPE=x11 INTRALINK_X11_TEST_DISPLAY="$DISPLAY".
   Build Release e verificar hashes; não sobrescrever binários.
7. Documentar resultados, falhas, PIDs e escopo; zero warnings,
   inglês UTF-8, arquivos <800 linhas, lockfile preservado,
   commits pequenos e push normal. Verificar CI e origin/main.
   Atualizar HANDOFF, relatório e super prompt. Não declarar
   lançamento público pronto sem gates físicos e de assinatura.

IntraLink — One workspace. Your devices. Direct, authenticated connections.

## Final evidence for this handoff
Functional commit d0a009ef338bc2789d6e6769052711ae636ad8ed. Read benchmarks/desktop-adaptive-credit-20261130.txt for full raw LAN and build evidence. 1114 ordinary executions passed (1005 primary +109 Windows scalar); two native stop-order checks passed. Release 0.22.0 Windows/Linux and 15 matching Rust hashes, lockfile unchanged. 24 paired generated-JPEG LAN cases/4320 records/1426729410 bytes. All eight adaptive trials stayed at 2, no dynamic transition on LAN, deterministic transitions passed. Dense p95 A fixed8/fixed2/adaptive 347.4415/143.4375/124.2585 ms and B 347.249/126.3115/138.612 ms; no consistent advantage over fixed2. Preserve opt-in. No physical 60 FPS or Android qualification. Prior hosted CI lost one runner communication; local scalar gate passed. Check origin/main and latest CI before starting; do not overwrite prior worktrees/candidates. Prioritize codec comparisons and measured calibration, not speculative default changes.
