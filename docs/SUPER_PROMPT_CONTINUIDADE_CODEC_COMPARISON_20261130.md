# MISSAO - INTRALINK: QUALIFICACAO BILATERAL DE CODECS E EVOLUCAO TEMPORAL

Continue o desenvolvimento efetivo, sem reiniciar ou descartar trabalho.
O repositório permanente é D:\IntraLink, branch main. Nesta rodada o
Windows principal DESKTOP-54A9GFC ficou OFFLINE após aplicar a otimização
Compact e passar 19 testes media::. Todas as fontes finais estão na
worktree Linux ~/IntraLink-codec-comparison-qualification-20261130
e na branch de qualificação qualification/codec-comparison-20261130.
Não confunda essa branch com uma publicação em main.
Antes de editar, leia HEAD local/remoto, git status, diffs, processos,
CI, docs/HANDOFF.md e este relatório:
benchmarks/desktop-codec-comparison-20261130.txt.
Leia também docs/PARALLEL-MEDIA.md, WORKSPACE.md, SECURITY.md,
TELEMETRY.md, BUILD-VALIDATION.md, ADAPTIVE-MEDIA.md e o prompt
SUPER_PROMPT_CONTINUIDADE_ADAPTIVE_CREDIT_20261130.md.

## Recuperação segura do Windows principal
1. Aguarde apenas se o usuário disponibilizar o dispositivo novamente;
   não prometer trabalho em background. Use os dispositivos online.
2. Ao retornar, CONFIRME o estado real. Os comandos de escrita de
   fixture/LAN tiveram timeout, logo não assuma se foram executados.
   A modificação de compact.rs foi confirmada localmente no Windows,
   teste 19/19. Hash final normalizado LF
   ad61bedbf9e330a18ea38bbff31908e0124d1182b710de9a34df891e6d9896e5.
   Preserve quaisquer mudanças concorrentes e dirty state; compare
   hashes, não use reset, checkout forçado ou overwrite.
3. Fetch da branch de qualificação, nova worktree Windows isolada se
   necessário; execute Rust1.96 fmt, Clippy estrito, testes, native
   stop orders e Release com wgc-preview,jpeg-parallel,resource-monitor,
   input-preview. Compare sources normalizados. Só promova main após
   reconciliar alterações e gates, fast-forward ou merge normal.
   O HEAD main anterior 47823624a906719ce049e00065ad2f95502223fa
   teve CI 46374942226 aprovada. Não force push nem altere firewall.

## Implementado e comprovado
- Compact: otimização byte-wise da validação de índices de paleta,
  widths 1/2/4, padding e validação integral antes de mutação.
  Sem novo formato, unsafe ou dependências. Teste exaustivo por
  cardinalidade, byte e cauda. A/B 30k operações/trial, 3 repetições
  por versão; Linux 2/3/4/5/8/16 cores antes 254,264/248,631/255,720/
  251,237/248,899/269,671 ms; depois 76,081/104,973/96,268/
  120,363/119,783/95,561. Segundo Windows antes 135,651/134,051/
  134,404/134,108/134,301/133,649; depois 35,349/53,286/48,686/
  57,373/57,352/46,709. Bytes/pixels exatos, 7 testes independentes
  before/after. Apenas operação isolada, não FPS end-to-end.
- Novo diagnóstico bound_temporal_codec_lan_comparison e
  bound_temporal_codec_loopback_comparison. Planos reais Encoder/Decoder,
  60 registros cada, 24 casos por direção (duas repetições reversas);
  v13 JPEG/Tiles/Compact e v14 JPEG, fixed8, 1080p60 teto, Q75.
  Cargas estática, overlay localizado de 32x24 e densa. Fonte gerada,
  ordenação/keyframes/deltas/repeats reais. Verifica bytes/metadata e
  fingerprint de TODOS os pixels decodificados por changed frame,
  antes de ACK; hash não criptográfico apenas diagnóstico. Observador
  Repeat não pode devolver erro, registra mismatch e falha antes de
  próximo changed ACK ou no End. QUIC pinning autentica.
- Loopback Linux PID868630 exit0, 24 casos 1440 registros, 968 changed,
  472 repeats, 286776058 bytes conciliados. Roles compartilham processo
  e tarefa, block_in_place pode pausar outra future; CPU/RSS sobrepostos.
  Não tratar como LAN física ou pipeline de captura/apresentação.
  Static JPEG/Tiles 143528B, Compact 127620B lossless+59 repeats.
  Local JPEG 8657565B, Tiles 1187427B (JPEG+59 tiles), Compact
  187388B (lossless+59 tiles; 60/60 source exact). 97,8% redução
  vs JPEG, 84,2% vs Tiles nessa cena. Dense todos 31034970B,
  fallback JPEG, source PSNR29,422dB. 26 FPS loopback denso
  com verificação de canvas; sem alegação física de 60 FPS.
- Windows secundário RTX3090/driver610.88, FFmpeg8.1.1 já instalado:
  testsrc2 1080p60 120 frames, H264 NVENC p4/ull/CBR8M e
  x264 ultrafast/zerolatency/8M threads4, GOP60 bf0 yuv420p.
  Ambos 120 frames decodificados strict, 2I+118P, 0B;
  NVENC 2015208B PSNR42,217795; x264 1994231B PSNR39,373347.
  Apenas capacidade externa, não integração ao produto, não
  comparar com JPEG de conteúdo diferente. Linux /dev/dri presente,
  VAAPI encode/decode real ainda não estabelecido. Não mudar driver,
  grupos, permissões ou firewall para testes.

## Próximas prioridades executáveis
1. Qualificar branch no Windows principal e realizar matriz LAN física
   nos dois sentidos com os executáveis originais de target; private
   .151 Windows / .152 Linux somente se confirmados e autorizados.
   UDP45940/45941 livres, identidades efêmeras separadas por ALPN,
   ready.json/peer.json fresh e transferidos atomicamente, nunca
   chaves privadas. INTRALINK_LAN_ROLE/LOCAL/REMOTE/PORT/PRECISE/DIR,
   ADAPTIVE_COMPARISON ausente/0. Teste ignorado
   bound_temporal_codec_lan_comparison; requer CODEC_LAN_PASS
   cases=24 records=1440 cada lado. Comparar payload, source
   MAE/PSNR, ACK p95/p99, RTT, completos segundos e decoder.
   Não confundir record FPS de repeats estáticos com changed FPS.
2. Investigar e implementar H264/codec temporal seguro e versionado
   apenas após qualificação de capacidades. Reuse H264 v9 diagnóstico
   isolado, crates/intralink-core/src/h264.rs, desktop/h264_check.rs,
   intralink-d3d11 e VAAPI probe existentes. Não expor decoder nativo
   a bitstream hostil antes de envelope rigoroso, bounds, containment,
   keyframe/epoch, negociação explícita, autorização/binding,
   fail-closed, cancelamento, regressões adversariais. Sem CUDA
   obrigatório e sem dependência de FFmpeg externa em produção
   sem decisão arquitetural/licenciamento. Comparar MESMAS imagens,
   fidelidade de texto/cores, latency e CPU/GPU/RSS, no B frames
   para baixa latência se escolhido; não forçar novo default.
3. Medir custo de decoder/packing e COW em deltas; loopback atual
   retém snapshot e faz cópia de canvas nos deltas. Investigar
   reciclagem segura ou publicação de tiles com prova de imutabilidade,
   evitando leitura de pixels obsoletos. Medir antes/depois.
   Manter os protocolos atuais; melhorar pacing/credits com
   medições reais, sem promover heurística adaptativa por falta
   de transições físicas no ciclo anterior.
4. Recuperação seletiva v15 em ALPN separado, epochs e keyframe
   barrier, global ordering/credits/bytes, bounded repair, stale/replay,
   timeout/FIN/stop e primary loss. Não enfraquecer consentimento.
5. Qualificar pipeline nativo 1200 records WGC/Xvfb, captura,
   encode/decode/apresentação, piores segundos e 1080p60 real;
   KVM espacial até oito dispositivos, input independente, lock/
   suspend/stop/reconnect, WAN só autorizado, Android indisponível.
6. Rust1.96 locked, fmt, Clippy -D warnings, core/transport
   lan-fixture e striped_fixture serial, app features por OS;
   Linux source ~/IntraLink-qualification-sysroot-20261128/env.sh
   antes CARGO_TARGET_DIR. Preservar arquivos <800 linhas,
   inglês UTF-8, lockfile, candidatos anteriores. Registrar
   resultados reais e limitações, commits e push normais, CI;
   atualizar handoff e próximo prompt. Use subagentes reais
   independentes se disponíveis; nesta rodada não havia ferramenta,
   dispositivos foram usados em atividades reais paralelas.

## Final qualification reference
Functional commit d4154a71b89a5afe8648e047f3b07052aa90df4a. Linux 495 regular tests, Xvfb native, 24 loopback cases, targeted Release plan test and strict Clippy/fmt passed. Release 0.22.0 verified, hashes in benchmark report, candidate ~/IntraLink-candidates/codec-comparison-qualification-20261130. VAAPI driver initialization on Linux returned -1; do not change system settings or claim acceleration without a successful driver/frame test. Qualification branch only; main unchanged until reconciliation and Windows/physical LAN gates. Verify actual remote HEAD and CI before continuing.
