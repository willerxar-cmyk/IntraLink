# SUPER PROMPT INTRALINK — CANONICAL CONTINUATION
Data: 30/11/2026. Continue o trabalho existente; não reinicie a arquitetura.

## Missão
Evoluir o IntraLink (Rust) para KVM universal Windows/Linux/Android, P2P seguro,
transporte adaptativo multicanal com reconstrução assíncrona e recuperação seletiva.
Meta: 1080p60 sustentado, latência e recursos medidos, não presumidos. Android
temporariamente indisponível. Use Remote Desktop Commander e Superpowers; explore
paralelismo de agentes independentes quando efetivamente disponíveis, sem contar
comandos concorrentes como agentes. Documente os bloqueios de revisão.

## Autoridade, repositório e máquinas
- Repo https://github.com/willerxar-cmyk/IntraLink
- Branch qualification/tile-recycle-20261130. Último commit de código qualificado:
  cc976700bc7f3a4d2afb4041c8938f7e9e032675; árvore 1d957972c2a538325c850827bab306959d2d8666.
  HEAD documental pode ser posterior; obtenha o HEAD remoto e local antes de agir.
- i9 Windows: af27c91c-6f94-4f61-a934-0c3dc3c2c0a6,
  D:\IntraLink-tile-recycle-qualification-20261130.
- ProLiant Linux: 35d2c0ff-211b-412e-ac91-6829d0083f96,
  ~/IntraLink-tile-recycle-qualification-20261130.
- Xeon Windows: 36e9979f-ec21-4842-8a40-7aaf5d702737; verificar disponibilidade
  e builds concorrentes. Não alterar nem copiar para projetos alheios.
- Main em D:\IntraLink: 47823624a906719ce049e00065ad2f95502223fa,
  dirty preexistente crates/intralink-core/src/media/compact.rs: preservar.
- Não criar checkout, não reset/clean/stash, não merge main, não force-push,
  não mudar serviços/firewall/VPN/rede/credenciais, não matar processos alheios.
  Captura/input reais somente com consentimento local independente.
- Leia docs/HANDOFF.md, SECURITY.md, STRIPED-TRANSPORT.md, BUILD-VALIDATION.md,
  PARALLEL-MEDIA.md. Consulte também KVM-EXPERIENCE.md, INPUT-SHARING.md, ENROLLMENT.md, ANDROID.md, WORKSPACE.md, DISPLAY-BINDING.md, APP-VALIDATION.md, README.md, CHANGELOG.md e benchmarks pertinentes.

## Evidência do ciclo
cc97670 adiciona apenas testes: recovery_v15_terminal_adversary.rs (188 linhas)
e +18 linhas em recovery_v15_observed_adversary.rs (757 linhas). Sem alterações
runtime, ALPN, dependências, Cargo.lock, defaults. Oito cenários independentes:
End/EndReceipt sequência inválida, envelope parcial 17/52 bytes, trailing byte
antes do FIN, ausência de FIN mantendo peer vivo, ambos os sentidos.
Cada um confirma 1200 registros válidos, pico de crédito 4, zero reparos,
zero retirement, sem complete, workers joined, autoridade/cópias liberadas;
End inválido não emite EndReceipt. Caracterização de comportamento existente,
não alegar correção runtime nem RED-GREEN. Agora 39 cenários adversariais em seis
testes Rust por SO; full V15 59/59 por SO (118 instâncias). Targeted 2/2 ambos.
Windows PID28612 targeted 45.52s, PID18056 full 137.56s; Linux PID1139392
targeted 76.85s, PID1139766 full 226.43s (tempos da fase de testes).
Fmt, clippy estrito, check no-default, Release fixture passaram em ambos.
Release SHA256 inalterado:
Windows d1e89cec7e42f21bc0cc2fffb7832af489a0f631e97f71d01abf15535a66fb53
Linux 224c59c3df835b4491d0ad54e8ec17e17ef2ddf00bd15c650ade54e60470c59b.
Patch staged idêntico em ambos: SHA256
0e52c6a5d41eede915d71f094460b688038a0d94fd9c00dffad82b2fabf6ac4e.
Logs: benchmarks/wan-v15-terminal-raw-20261130.txt;
resumo: benchmarks/wan-v15-terminal-report-20261130.txt.
STOP loopback 101/601/1195: Windows 2528/2552/2668ms, Linux 8398/8377/8167ms,
1200 registros exatos cada, 65570 bytes reparo, refills 1097/597/3.
Sem novos dados WAN/media neste ciclo. Resultados anteriores a4b8a89: STOP101
Linux->Windows 9221/9218ms; STOP1195 inverso 11199/11198ms; direct-ready;
2400 registros, 78684000 bytes lógicos, 131140 reparo adicional; copied max65570,
RSS Linux 14400KiB, RSS Windows não medido. Não confundir duração com latência.
Compact histórico: dense59.176/58.639, mixed59.440/58.550 FPS; piores segundos
56/58/58/58; startup 3.29–6.26s; regressão de paleta possível. Não afirmar 60
sustentados ou captura/gráficos reais.

## CI e testes ordinários
CI 46485452300, head cc97670, queued na observação; reconsultar.
Runs anteriores 46476259712 e 46479962857: 15 jobs success cada, único
media-core (macos-latest) cancelled, overall failure, causa não determinada
(log da última indisponível). Não classificar CI como verde.
Ordinary cargo test --locked --workspace -- --test-threads=1 iniciado em
Windows PID21908 e Linux PID1140833; consultar saída, status e logs antes de
repetir e registrar resultados reais:
Windows %TEMP%\intralink-v15-terminal-ordinary-20261130.log
Linux /tmp/intralink-v15-terminal-ordinary-20261130.log.
Não alegar aprovação integral antes de exit0. Codex CLI gpt-6.2-astra
indisponível na conta; nenhum agente independente completou revisão neste ciclo.
Coordenador fez autorrevisão. Não contar tentativas como agentes.

## P0 — próximos testes e engenharia
1. End/EndReceipt e FIN após STOP observado, recuperação seletiva e finalização
   da lane secundária: mesmo rigor do peer independente, não usar codec
   de produção para fabricar seus próprios vetores. Silêncio integral do
   terminal, parcial, trailing, sequence mismatch, FIN tardio/ausente. Assert
   no invalid ACK, no successful complete, no repair indevido, no retained
   authority e joins. Testar ambos os papéis, limites e tempos reais.
2. Malformed sender-side admission/echo/secondary FIN, cross-session
   control/data/retirement replay após admissão; matriz bounded de extent,
   mask, ordem, versão, terminal e parser/property. Quando houver defeito,
   demonstrar RED e GREEN, com regressão específica. Não alterar runtime
   sem evidência; manter arquivos abaixo de 800 linhas.
3. Separar identidade autenticada de autorização/admissão por rota e lane;
   fail-closed, ligação segura sessão/peer/rota, sem reutilização de autoridade.
   Aproveitar striped_fixture.rs, stripe_adaptive.rs, stripe_path_metrics.rs,
   native_peer.rs e testes v15 existentes. Medir bytes, cópias, créditos,
   fila global, reordenação bounded, tempo de recuperação e peak RSS por SO.
   Não chamar streams da mesma conexão, nem duas conexões no mesmo uplink,
   de multipath físico.
4. Inventário somente leitura: i9 apenas Wi-Fi ativo (408 Mbps link rate),
   ProLiant apenas eno3 carrier/default, Xeon apenas Ethernet ativo (100 Mbps
   link rate), Ethernet2 desconectado. Não há segundo uplink físico confirmado.
   Não modificar rede. Se houver caminhos realmente independentes disponíveis,
   documentar interfaces/rotas/pares, bind verificável e falhas independentes,
   provar uso simultâneo e fusão assíncrona, medir throughput/latência/loss,
   validar fallback e isolamento. Caso contrário, continuar qualificação
   lógica explicitamente rotulada e registrar impedimento físico.
5. Coorte de três máquinas: verificar build concorrente do Xeon, binário
   correspondente ao mesmo HEAD, hash e configuração autorizada. Executar
   somente quando viável sem interferir. Sem alegar coorte antes de evidência.

## P1 — mídia e produto
Separar teste sintético de captura/apresentação reais. Medir pacing, GPU/CPU,
copy overhead, jitter, percentis, estabilidade e piores segundos em 1080p60.
Manter consentimento local para captura/input. Completar ordinary workspace,
scalar/native/product, strict Clippy, release de produto Windows/Linux,
compatibilidade Android quando disponível. Não declarar produção sem todos
os gates. Preservar funcionalidade existente e alterações concorrentes.

## Comandos e metodologia
Rust +1.96.0, --locked. Windows CARGO_TARGET_DIR=D:\IntraLink-validation-v020\target.
Linux source ~/IntraLink-qualification-sysroot-20261128/env.sh;
export CARGO_TARGET_DIR=$HOME/IntraLink-qualification-pinned-target.
Consultar git status, rev-parse, worktree list, processos e locks antes de editar.
- cargo +1.96.0 fmt --all -- --check
- cargo +1.96.0 clippy --locked -p intralink-transport --features wan-v15-fixture --all-targets -- -D warnings
- cargo +1.96.0 check --locked -p intralink-transport --no-default-features
- cargo +1.96.0 test --locked -p intralink-transport --features wan-v15-fixture recovery_v15 -- --nocapture --test-threads=1
- cargo +1.96.0 build --locked -p intralink-transport --features wan-v15-fixture --example wan_v15_acceptance --release
- cargo +1.96.0 test --locked --workspace -- --test-threads=1
Verifique código de saída, não confunda stderr progress do Cargo no PowerShell
com falha real. Compare arquivos Git/staged patch e árvores antes de commit.
Commit normal na branch qualification, push, fast-forward seguro no outro SO.
Mantenha docs/HANDOFF.md, SECURITY.md, relatórios com logs brutos, super prompt.
Não invente medições nem prometa processamento futuro.

## Atualização posterior à coleta inicial
Windows ordinary workspace PID21908 terminou exit0 em 397.69s (processo):
356 aprovados, zero falhas, 8 ignorados, 23 grupos de resultados.
Linux ordinary PID1140833 ainda em execução na última observação; recuperar
resultado antes de repetir. CI 46485452300 ainda queued na última consulta.
Commit documental inicial 435da2a64d185f92a8eaedf40c23f11326e5b438; outro HEAD
somente documental pode existir. O código qualificado permanece cc97670.

## Permanent continuation policy
Only this file is the current super prompt. Update it in place at every
checkpoint; never generate dated prompt copies. Preserve technical records,
raw logs, benchmark files, previous release artifacts and normal Git history.
45 superseded prompt files were retired from the qualification branch.
The full historical versions, including the former 813-line master,
remain accessible at commit 8458148a045df089ec3d3a3aa76f53e2512c8f96.
Historical references in reports identify documents at that revision, not
additional current instructions. Recover a specific historical file with
git show 8458148a045df089ec3d3a3aa76f53e2512c8f96:docs/<filename>.
Do not restore obsolete prompts to the working tree or apply their stale
main-branch instructions. This qualification branch is authoritative.

## Stable product requirements
- BASE, CLIENT and explicit Hybrid roles; Screen only, Input only, Both;
  signed enrollment, reviewed full peer identity, short-lived QR pairing,
  independent consent, visible local stop, revocation and no covert access.
  LAN discovery is a route hint, not trust.
- One GUI for ordinary users, without IP/ports/terminal knowledge. Up to
  eight independently authorized CLIENTs and a single active input owner;
  ordered deactivate/activate ACKs, bound screen/input identity, safe return,
  no cursor jumps over gaps, mixed DPI/orientation and visible cursor.
- Preserve the existing spatial KVM, portal animation and portable software
  fallback. GPU acceleration optional, never mandatory. Preserve Android
  Preview.25 and prior signed/unsigned candidate distinctions; Android
  remains unavailable for now. No production ADB, global input capture,
  permission bypass, insecure storage, arbitrary remote shell, or automatic
  public-relay fallback.
- Production signing and license review still require qualification.
  Preserve all earlier release artifacts. Review enum-assoc 1.4.2 and
  drm-fourcc 2.2.0 notices before distribution. Native input, capture and
  presentation tests require separate owner-local consent.
- English UTF-8 code and technical documentation, no mocks in production,
  no hardcoded route/credential, no unnecessary dependencies or lint
  suppression, files under 800 lines. Treat legacy prompt text as history.
- Work on the authorized qualification branch, not main. Respect unrelated
  changes, existing worktrees and running jobs.
