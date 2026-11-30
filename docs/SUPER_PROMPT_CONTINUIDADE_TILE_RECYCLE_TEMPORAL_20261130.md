# MISSÃO — INTRALINK: CONTINUIDADE, LATÊNCIA DE TILES E CODEC TEMPORAL

Continue efetivamente o desenvolvimento do IntraLink via Remote Desktop Commander.
Não reinicie, descarte alterações, use reset/checkout forçado ou faça force-push.
Use o máximo de subagentes autônomos realmente disponíveis, com tarefas independentes
e integração central. Nesta rodada não havia ferramenta de subagentes; três
computadores foram utilizados efetivamente. Não chame processos comuns de agentes.

## Fonte de verdade e estado a verificar

- Repositório permanente: D:\IntraLink, branch main.
- HEAD remoto main verificado: 47823624a906719ce049e00065ad2f95502223fa.
  CI 46374942226 aprovada. O Windows principal voltou nesta rodada; main local
  contém UMA alteração não commitada em crates/intralink-core/src/media/compact.rs,
  normalizada LF SHA256 ad61bedbf9e330a18ea38bbff31908e0124d1182b710de9a34df891e6d9896e5,
  exatamente igual à alteração anterior qualificada. Não a descarte.
- Branch anterior qualification/codec-comparison-20261130:
  6294d0e6a3fca4bf018f6053252a03a2c7983d12. Worktrees
  D:\IntraLink-codec-comparison-qualification-20261130 e
  ~/IntraLink-codec-comparison-qualification-20261130. Linux/Windows qualificados
  localmente; LAN física ainda bloqueada. Windows 514 testes regulares,
  Clippy/fmt, native precise stop orders e Release 0.22.0 passaram.
- NOVA branch qualification/tile-recycle-20261130, commit funcional
  434ae9ec7bfd8ead0f9930f4c5878f7e5d336deb, worktrees
  ~/IntraLink-tile-recycle-qualification-20261130 e
  D:\IntraLink-tile-recycle-qualification-20261130. Consulte HEAD publicado
  e evidências finais no relatório; não confundir com main.
- Leia integralmente docs/HANDOFF.md, docs/WORKSPACE.md, docs/CODECS.md,
  docs/PARALLEL-MEDIA.md, docs/TELEMETRY.md, docs/SECURITY.md,
  docs/BUILD-VALIDATION.md, docs/ADAPTIVE-MEDIA.md, docs/STRIPED-TRANSPORT.md,
  docs/SUPER_PROMPT_CONTINUIDADE_CODEC_COMPARISON_20261130.md,
  benchmarks/desktop-codec-comparison-20261130.txt,
  benchmarks/desktop-tile-recycle-20261130.txt e
  benchmarks/temporal-dense-external-20261130.json.
- Confirme git status, HEAD, origin, CI, dispositivos, processos/locks,
  hashes e candidatos antes de alterar código. Preserve todas as worktrees.

## Estado implementado

1. Reciclagem de superfícies de tiles em produção: media/replay.rs deriva
   ValidatedDelta e DirtyTiles de payload totalmente validado; máscara fixa
   de 32 u64 (2040 tiles máximos). Não confiar em máscara do peer. Surface
   mantém uma alocação aposentada, até 1920x1080 u32, mais máscara. Se spare
   exclusivamente possuído e histórico/geometria conhecidos, sincronizar
   apenas pixels absolutos das regiões alteradas desde o base; depois aplicar
   delta. Acima de metade do grid, cópia contígua. Se spare ainda compartilhado,
   criar cópia nova; nunca modificar snapshot retido. Active único acumula
   união de tiles; generic update/keyframe limpa prova; erro invalida stream,
   limpa spare/journal, preserva snapshots publicados. Sem unsafe, sem novo
   wire, configuração, autorização, ACK ou mudança de input epoch.
   decoder_surface.rs integra método no workspace e diagnostic codec. Só
   via especializada quando TILE_TAG e configuração anterior exata. Android
   acceptance permanece no decoder Vec existente. Histórico do reproducer
   presentation_retired_canvas_compare.rs usa fontes exatas anteriores;
   não tentar compilar a nova presentation.rs isoladamente sem core/media.
   Testes incluem alocação, várias gerações retidas, history union, geometria,
   entrada malformada, comparação integral e real Compact mixed/dense.
   Core 155 testes em ambos OS e aplicação Windows199/Linux180 passaram.
2. Microbenchmark 120 updates 1080p, 3 trials alternados por implementação,
   uma superfície retida, 1/16 tiles por registro. Linux medianas
   292,569->3,323ms e 245,646->8,832ms; Windows 262,635->1,893ms e
   210,981->2,397ms. Exact pixels; ganhos de operação isolada, não FPS
   real KVM. Primeira atualização ainda pode copiar base inteiro; custo
   extra de até ~8MiB por superfície, exclui outros recursos.
3. Comparação H264 EXTERNA com fonte idêntica: tools/temporal_dense_compare.py
   gera quatro fases da fonte real Rust e 60 registros 1080p60; fingerprints
   159480d24fdc8836,39c7f22fdccdaf36,2e90074a20603e36,fb9b8d7d76d33d36.
   Segunda máquina Windows RTX3090, FFmpeg8.1.1, H264 High, BT709 limited
   yuv420p, GOP60 no B. NVENC nominal8M 1193536 bytes RGB PSNR19,395927;
   16M 2187210/20,598268; x264 8M 1036804/17,381381; 16M 2094548/19,335815.
   60 frames cada, todos strict decode, 1I+59P. JPEG Q75 mesma fonte
   ~31034970B, 29,422dB. Não são quality-matched; H264 perde fidelidade
   considerável. NÃO promover esses perfis por compressão apenas.
   Sem FFmpeg runtime, sem decoder remoto arbitrário, sem claim de
   aceleração decode GPU. Linux VAAPI driver initialization falhou no ciclo
   anterior; não mexer driver/grupos/permissões. Existe v9 H264 diagnóstico,
   native WGC/QUIC loopback, trusted origin, restricted worker, packetizer,
   producer e exact mode negotiation. Leia código e docs AVC antes de evoluir.
4. LAN física: Windows retornou com IP privado Wi-Fi 192.168.1.134, Linux
   192.168.1.152 eno3; conferir novamente antes de qualquer teste. UDP45940/
   45941 livres, fresh cards pinned identities per ALPN transferidos
   atomicamente. Tentativas anteriores com candidato 6294d0e falharam
   em ambos sentidos ANTES de primeiro quadro (deadline). Causa não provada.
   Não modificar firewall/rede/rotas, não mascarar com relay ou fallback.
   Nenhum cenário físico aprovado nesta rodada. Main permanece intacta.

## Prioridades executáveis

P0 — Diagnosticar LAN de modo não invasivo. Confirme endereços da mesma
máquina, portas livres, rotas e network category sem editar, use prova
mínima QUIC autenticada nos mesmos dois dispositivos autorizados,
identidades efêmeras e payload gerado. Instrumentar etapa exata de
handshake/accept/binding/record/End para distinguir timeout. Não usar
pings como prova de QUIC. Se indisponível, registrar erro, continuar
loopback e código; não abrir firewall. Repetir bound_temporal_codec_lan_comparison
com 24 casos/1440 records por direção, cards fresh, ambas roles fix8.
Depois validar ambas as branches e reconciliar main local de forma segura,
sem apagar a alteração idêntica; preservar via commit/worktree/stash
específico só após confirmar estado real. Fast-forward/merge normal;
não sobrescrever alterações concorrentes. Não promover main sem gates.

P0 — Codec temporal de maior fidelidade: comparar 4:4:4 e perfis bitrate/
qualidade mais altos no MESMO RGB gerado, medir PSNR/MAE, texto pequeno,
crominância, delta localizado/denso, GOP, encode/decode e bytes reais;
CPU/GPU/RSS, latência e limites. Perfis 4:2:0 atuais insuficientes.
Considerar H264 High444 ou codec adequado em ALPN/perfil NOVO e negociação
explícita após compatibilidade real dos endpoints; não alterar v9/v13/v14
nem fingir compatibilidade com decoder existente. Não forçar CUDA,
FFmpeg externo não é runtime. Investigar licença/portabilidade; native
D3D11/NVENC e restricted decoder existentes, libva driver não inicializou.
Antes de aceitar bitstream remoto: validar envelope/SPS/PPS/geometry/
DPB/order/GOP/AU/epoch, containment efetivo com watchdog, limites CPU/RAM/
GPU, processo isolado e saída validada, fail closed, testes adversariais
e recuperação explícita. Não entregar bytes hostis a decoder nativo
apenas porque parser estrutural passou. Manter Compact para UI exata.

P0 — v15 recovery/resync separado: uma autoridade global de sequence,
credits e bytes, epoch/keyframe barrier, selective repair de range,
dedupe/replay/stale epoch/FIN/timeout/primary loss/stop, bounded buffers.
Manter v14 terminal e input independente. Não reimplementar v5 fixture
sem antes inspecionar código; integração produto ainda não comprovada.

P1 — Medir tile-surface reuse em aplicação real sem full-canvas fingerprint
no hot path, mas com qualificação de pixels completa fora do cronômetro;
variações de snapshots concorrentes e 8 workspaces, densidade de tiles,
CPU/RSS e piores segundos; avaliar limiar metade do grid em vez de
assumir ótimo. Manter delta full-copy fallback e qualidade.
P1 — Refinar adaptive credits usando evidência real; ciclo anterior todas
8 execuções adaptativas ficaram em 2. Manter opt-in, não afirmar transições
dinâmicas na LAN sem teste. Telemetria live bounded, no private content.
P1 — Pipeline native gerado WGC 1200 records staged+precise e Xvfb,
1080p60 sustentado, física de apresentação e input com consentimento local.
Mouse tunnel/espacial, pareamento, oito dispositivos, lock/suspend/reconnect.
WAN só origem HTTPS confiável fornecida e consentimento; Android indisponível.

## Gates e disciplina

Rust1.96.0 --locked, cargo fmt --all -- --check, Clippy -D warnings
core/transport e app all-targets. Windows features
wgc-preview,jpeg-parallel,resource-monitor,input-preview;
Linux desktop-preview,jpeg-parallel,resource-monitor,input-x11-preview.
Scalar desktop-preview também. Linux source
~/IntraLink-qualification-sysroot-20261128/env.sh ANTES de CARGO_TARGET_DIR
=$HOME/IntraLink-qualification-pinned-target; Windows target
D:\IntraLink-validation-v020\target. Não matar processos concorrentes,
não competir por CPU durante benchmark físico. Rodar core, transport
lan-fixture e striped_fixture serial; app, native_precise_parallel_client_stop_orders,
Xvfb isolado native_xvfb_parallel_combined_client_bound_lanes com
-noreset -nolisten tcp, unset WAYLAND_DISPLAY SSH_CONNECTION SSH_TTY,
XDG_SESSION_TYPE=x11 INTRALINK_X11_TEST_DISPLAY="$DISPLAY".
Ignored tile_surface_recycling_comparison e
bound_temporal_codec_loopback_comparison; LAN só se rota autorizada.
Preserve Cargo.lock, inglês UTF-8, arquivos <800 linhas, zero warnings.
Registre hashes, PIDs, resultados, falhas, limitações e decisões reais.
Preserve binários anteriores e candidatos não sobrescritos. Release
local não equivale lançamento público assinado. Atualize HANDOFF,
relatório, novo super prompt, commit/push e verifique origin/CI.

IntraLink — One workspace. Your devices. Direct, authenticated connections.

## Fechamento e evidências desta revisão
Commit funcional 434ae9ec7bfd8ead0f9930f4c5878f7e5d336deb. 689 testes regulares novos core/app (155+199 Windows, 155+180 Linux), ambos native stop orders, fmt/Clippy e 10 hashes Rust idênticos. Teste Release Linux QUIC 24 casos/1440 registros/968 changed/472 repeats/286776058 bytes, referência de todos os canvases verificada. Local Tiles/Compact decode/surface p50 41,5/49us contra 3780/3827us no ciclo anterior (execuções distintas, não extrapolar FPS). Windows novo Release 0.22.0 passou; Linux novo executável de testes Release preservado, produto Release Linux novo AINDA não recompilado. Relatório contém hashes, falhas LAN e resultados brutos. Reexecutar transport completo e scalar no novo commit antes de promover main. Nenhum teste físico LAN concluído nesta rodada; main intacta. Consulte o HEAD remoto desta branch e a CI atual antes de prosseguir.
