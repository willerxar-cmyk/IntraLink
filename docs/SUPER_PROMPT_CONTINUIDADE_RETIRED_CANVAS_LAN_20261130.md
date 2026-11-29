# MISSÃO — INTRALINK: CODECS EFICIENTES, LATÊNCIA REAL E RECUPERAÇÃO

Continue efetivamente no repositório permanente D:\IntraLink, branch main,
via Remote Desktop Commander. Verifique HEAD local/remoto, status, CI,
locks, processos, worktrees e candidatos antes de editar. Preserve todo o
trabalho concorrente e os artefatos anteriores; não reinicie nem use reset.
Use o máximo de subagentes autônomos realmente disponíveis; neste ciclo
a ferramenta não existia. Foram utilizados três computadores em tarefas
independentes e validação bilateral. Não chame processos comuns de agentes.

## Contexto obrigatório
Leia docs/HANDOFF.md, docs/PARALLEL-MEDIA.md, docs/WORKSPACE.md,
docs/SECURITY.md, docs/TELEMETRY.md, docs/BUILD-VALIDATION.md,
docs/SUPER_PROMPT_CONTINUIDADE_BOUND_LOCAL_POLICY_20261129.md,
docs/STRIPED-TRANSPORT.md, docs/ADAPTIVE-MEDIA.md, docs/ORDERED-PIPELINE.md,
docs/STAGED-READBACK.md e benchmarks/desktop-retired-canvas-lan-20261130.txt.
Consulte o HEAD publicado e a revisão funcional registrada no relatório.

## Estado comprovado neste ciclo
- Novo PresentationSurface mantém no máximo UMA alocação aposentada
  (capacidade <=1920*1080 u32; ~7,91 MiB extras por superfície) e a
  recupera somente com propriedade exclusiva. Keyframe completo deve
  substituir todos os pixels; snapshot anterior imutável; delta COW,
  ordenação, geometria, falha invalidante e reutilização da alocação
  ativa única preservados. Nenhuma alteração de protocolo ou codec.
- Microbenchmark isolado no segundo Windows: 240 substituições 1080p
  por execução, três repetições alternadas por versão. Entrada vazia
  240->1, superfícies inicializadas recuperadas 0->239, medianas
  1353,435->276,318 ms (~79,6% menos tempo da operação isolada).
  Outras cargas na máquina; não é ganho do decoder JPEG ou do KVM.
- Novo diagnóstico ignorado Release bound_jpeg_bilateral_lan_comparison:
  JPEG pré-codificado, resolução 1080p, quality75, teto60 FPS, 60
  registros por caso, duas repetições por perfil/carga/direção.
  v13/8; v14/8,4,2,1. Ambos aguardam decode válido antes do ACK no
  diagnóstico; o ACK de produção v13 continua queue-admission.
  Identidades efêmeras DISTINTAS por ALPN em ambos os lados.
  Primeira tentativa com mesma identidade entre listeners concluiu
  nove casos e falhou no retorno v14->v13 (erro ALPN); corrigido no
  diagnóstico sem fallback, hipótese de cache de rota, sem prova
  causal isolada. Teste normal de validação dos cartões rejeita IDs
  repetidos/locais, rota incompatível. Cartões públicos lidos com limite
  e transferidos atomicamente sem exportar chave secreta.
- Windows Wi-Fi 192.168.1.151 host preciso -> Linux Ethernet
  192.168.1.152 viewer; retorno Linux host Tokio -> Windows viewer.
  UDP 45940/45941 usados após confirmação de endereços atribuídos e
  disponibilidade. 40 cenários corrigidos, 2400 frames, 792627450 bytes
  úteis exatos, contadores por cenário conciliados, quatro processos
  exit0. Nenhuma captura pessoal/input/vault/firewall/route alterada.
- A Windows->Linux active viewer FPS visual v13/8 60,538; v14/8
  60,776; 4 60,026; 2 57,184; 1 33,947. Denso 22,828/22,164/
  20,564/21,558/11,768. B Linux->Windows visual 56,920/56,666/
  52,866/56,080/46,035; denso 20,892/20,715/21,125/21,210/15,991.
  Wall FPS inclui setup/End; primeira tentativa por direção pode
  incluir atraso de handshake. Active FPS de recepção em 60 registros
  pode ultrapassar 60 por burst; não comprova fonte/presentação.
- Cap1 perde throughput; cap2 interessante, não é padrão automático.
  Dense ~517 kB/registro exige ~31 MB/s (~248 Mbps) para 60 FPS sem
  overhead; goodput medido ~10-11 MiB/s. Não assumir capacidade
  independente do link. Linux p95 decode denso ~35ms; Windows
  ~15-20ms nessa LAN. Não houve medida de RTT, perdas, GPU ou idade
  cross-host; usar relógios locais separados. Nenhum ganho geral v14
  comprovado. v13 padrão e v14 explícito permanecem.
- CI anterior 46322605179 concluída com sucesso. Veja relatório para
  novos gates, revisão, artefatos, hashes e falhas iniciais.

## Próximas prioridades executáveis
1. Instrumentar RTT/ACK/credit backlog, tempo de espera local do
   transporte e fases de decoder (inspeção de restart, decode por
   strip, packing RGB/u32, alocação/superfície), com amostras limitadas.
   Não subtrair relógios de hosts diferentes. Comparar mesmas imagens,
   carga, qualidade e hardware, alternar repetições. Medir CPU/RSS/GPU
   e piores segundos. Refinar decoder denso (workers persistentes
   somente se medições demonstrarem ganho, orçamento global e join;
   sem cópias extras ou starvation multiworkspace).
2. Criar benchmark bilateral real Compact/Tiles/JPEG v13, v14 JPEG,
   incluindo conteúdo estático, movimento localizado e denso, com
   referência de fidelidade, bytes reais, pressão e qualidade explícita.
   Avaliar H264 hardware/CPU (WGC/NVENC não obrigatório, VAAPI conforme
   capacidades), codecs temporais e transporte em versão explícita.
   Não promover diagnóstico H264 v9 a produto sem negociação, decode
   seguro, referência/keyframe, limites e testes adversariais.
3. Implementar política local de créditos adaptativos com histerese
   baseada em RTT, atraso de ACK e backlog; manter cap tipado 1..8,
   sem aumento do limite aprovado, ACK só após decode em v14,
   sem quedas de fidelidade artificiais ou descarte de delta.
   Separar pressão intencional de congestionamento; validar em LAN
   nos dois sentidos com repetição de casos longos.
4. Evoluir v15 recovery/resync em ALPN separado, epoch e barreira de
   keyframe, uma autoridade de créditos/bytes globais, reparação
   seletiva apenas do range faltante, autenticação/binding, replay/
   stale-epoch, FIN, cancelamento, primary loss, timeout e rollback.
   Não remover confirmação ou introduzir fallback silencioso.
   Considerar a descoberta de interação de cache de rota/ALPN:
   testar identidades/candidatos distintos e isolamento de capacidades
   no produto real, sem alterar grants existentes.
5. Qualificar native capture + encode + transporte + decode +
   apresentação real (WGC gerada 1200 registros com --pipeline-staged
   --precise-pacing; separar diagnóstico fixed v8 do produto v14).
   1080p60 físico sustentado e qualidade seguem gates abertos.
   KVM espacial, mouse túnel, pareamento guiado, oito dispositivos,
   stop/lock/suspend/reconnect, WAN só origem HTTPS confiável e
   consentimento explícito. Android indisponível.
6. Gates Rust 1.96.0 locked, fmt, Clippy -D warnings, core, transporte
   lan-fixture (grupo striped_fixture serial), app Windows
   wgc-preview,jpeg-parallel,resource-monitor,input-preview;
   Linux desktop-preview,jpeg-parallel,resource-monitor,input-x11-preview.
   Linux sysroot existente ~/IntraLink-qualification-sysroot-20261128/env.sh
   antes do CARGO_TARGET_DIR; Xvfb isolado -screen 0 1024x768x24
   -nolisten tcp -noreset, unset WAYLAND_DISPLAY SSH_CONNECTION SSH_TTY,
   XDG_SESSION_TYPE=x11 INTRALINK_X11_TEST_DISPLAY="$DISPLAY".
   Sem injeção em tela pessoal. Repetir native_precise_parallel_client_stop_orders,
   native_xvfb_parallel_combined_client_bound_lanes e benchmark LAN
   somente entre máquinas autorizadas. Veja docs/BUILD-VALIDATION.md.
7. Preservar Cargo.lock, módulos <800 linhas, inglês UTF-8, zero warnings.
   Registrar falhas e correções, medições, bytes, SHA256 e PIDs,
   builds Release, commits incrementais e push sem force. Verificar
   origin/main, CI e atualizar HANDOFF e novo super prompt.
   Não promover release público antes de gates físicos e de assinatura.

IntraLink — One workspace. Your devices. Direct, authenticated connections.

### Final local qualification reference
Functional commit: d7fc10fb4faf41f14d71f1a572c874bf6191f501. Windows/Linux fmt, strict Clippy, 981 regular test executions, two native combined regressions and Release builds passed. Corrected candidates (0.22.0) preserved in dist/retired-canvas-lan-isolated-qualification-20261130 and ~/IntraLink-candidates/retired-canvas-lan-isolated-qualification-20261130; see benchmark report for SHA256, initial failure and corrected runs. Inspect actual HEAD, origin/main and CI before continuing.
