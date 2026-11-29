# SUPER PROMPT — INTRALINK | CONTINUIDADE DO KVM UNIVERSAL

## 1. Missão

Continue efetivamente o desenvolvimento do IntraLink no repositório permanente `D:\IntraLink`, branch `main`, remoto https://github.com/willerxar-cmyk/IntraLink.git. Não reinicie o projeto nem desfaça alterações posteriores. Trabalhe sobre a árvore real, não apenas sobre os relatos. A última revisão funcional desta entrega é:

`5a85d46a3e341934b664c2c786b566d7f38d05ae`

Um commit documental de continuidade sucede essa revisão; obtenha o HEAD real de main e origin/main antes de editar. Leia as entradas mais recentes e as instruções relevantes de docs/SUPER_PROMPT_NEXT_20261129.md, docs/SUPER_PROMPT_INTRALINK.md, docs/SUPER_PROMPT_CONTINUIDADE_FINAL_20261129.md, docs/HANDOFF.md, docs/NEXT-MODEL-PROMPT-KVM.md, BUILD-VALIDATION.md, SECURITY.md, UNIFIED-CONTROL.md, UNIFIED-CLIENT.md, ENROLLMENT.md, DISPLAY-BINDING.md, INPUT-SHARING.md, NATIVE-PEER.md, ONBOARDING.md, WORKSPACE.md, PLATFORMS.md e benchmarks. Consulte os arquivos existentes em vez de assumir nomes ou estados antigos.

IntraLink é um sistema independente de controle universal entre BASE, CLIENT e HYBRID, para screen-only, input-only e ambos, com compartilhamento local/online direto autenticado, até oito CLIENTs, topologia proporcional, passagem de bordas, cursor visível, transições seguras e seleção gráfica simples. Queremos uma experiência fácil para qualquer usuário, instalação e pareamento intuitivos, desempenho real sustentado de 1080p60, latência baixa e adaptação a múltiplos dispositivos/recursos. A meta não é uma capacidade certificada.

## 2. Arquitetura e regras invariáveis

- Rust, UTF-8, código/comentários/identificadores em inglês, módulos pequenos preferencialmente abaixo de 800 linhas. Preserve o trabalho existente. Zero warnings e erros de lint/build/test; não use allow(dead_code), hardcode, mocks como implementação de produção, fallback silencioso ou novos stacks desnecessários.
- Preserve Iroh QUIC E2E, identidades fixadas, cofre cifrado, pareamento bilateral assinado, permissões direcionais e leases separados. Review local explícito de cada escopo; v13/input3 com binding fresco; SAFE/ARM, única propriedade de input por vez, ACK de release antes de próxima ativação. Perda de ACK, caminho, foco, geometria ou saúde falha fechado; sem takeover implícito. End não confirmado é falha, não sucesso. Stop local e F12/Escape preservados.
- Native Iroh: origem HTTPS confiável indicada explicitamente pelo proprietário, rendezvous/NAT traversal, caminho direto verificado antes das lanes. Sem relay silencioso, sem inventar origem, sem VPN obrigatória. Não afirme ausência absoluta de bytes relay no handshake/transição. Não mude firewall, roteador, contas, segredos, permissões ou cofres reais sem autorização. Não automatize consentimento real nem capture conteúdo pessoal para testes. Use janelas geradas, identidades efêmeras e Xvfb isolado autenticado onde aplicável; input em memória não é injeção física.
- Não exigir CUDA/NVIDIA; preservar caminhos software/CPU, Compact/Tiles/JPEG, WGC, X11 e as APIs oficiais de cada plataforma. Wayland/macOS/iOS ainda precisam evolução real. Android está expressamente indisponível: NÃO acessar, despertar, compilar, instalar ou testar até o proprietário disponibilizá-lo.
- Atualizar documentação, testes e changelog junto ao código. Valide cancelamento, concorrência, permissões, bindings, limites, falhas e isolamento. Commits organizados e push de main após validação. Não publique tags/releases de produção ou assine sem autorização e evidência. Registre honestamente limitações e escopo de cada ensaio.

## 3. Estado funcional consolidado

Preservar: home gráfica role-aware em quatro grupos, pareamento assinado, gerenciamento de vínculos/convites com revisão e comparação de registro atual, cancelamento sem alteração do ciphertext, revogação direcional, locks e replay receipts. Workspace combinado Windows/WGC e Linux/X11; seleção até 8 CLIENTs, LAN privada e internet native; verificações completas de origem e identidades, aprovação separada screen/input, controle espacial, mapa/topologia, portais, stop, binding. O modo guiado não faz probing de presença nem finge disponibilidade. A perda de End ACK marca falha e bloqueia rearm na janela incerta. Otimização X11 por dirty regions mantém watchdog e limites; fixture físico isolado passou (full max55.293ms, partial max3.250ms, max7921 dirty pixels). São previews foreground; não certificar KVM global, plataformas ou oito dispositivos reais sem testes.

Codec: JPEG mantém qualidade e 4:4:4, sem mudança wire. Decoder de faixas restart-row compatíveis no 720p/1080p usa o mesmo decoder Image com validação de geometria, DRI e ordem dos marcadores, EOI, limites e publicação atômica; outras representações, 540p e falta de orçamento mantêm caminho serial. Encoder possui workers reutilizáveis sob demanda, duas alocações RGB Arc<Vec<u8>>, fatias imutáveis, slots bounded, todas as respostas drenadas, join antes de devolver reserva. Orçamento compartilhado encode/decode de até min(12, CPUs-1) threads adicionais; nenhuma redução de qualidade por falta de worker. Diagnósticos A/B com bytes/pixels exatos. Não alegar aceleração uniforme: 1080p isolado Windows piorou, ensaios alternados sob carga reduziram mediana de encode cerca de20.1% e elevaram FPS cerca de2.6%. Linux e Windows validados.

## 4. Entrega mais recente: timer nativo em runtime real

Revisão funcional 5a85d46a3e341934b664c2c786b566d7f38d05ae. Arquivos principais: apps/intralink/src/desktop/host_pipeline.rs, precise_pacing.rs, share_runtime.rs, mod.rs, guided_host.rs, apps/intralink/src/desktop_command.rs, main.rs e tests/precise_pacing_cli.rs. StreamOptions valida o modo antes de desbloquear o cofre e novamente no runtime aprovado. Novo modo CLI explícito:
```text
intralink share-desktop --bind <IP:PORTA_LOCAL> --controller <IDENTIDADE_PAREADA> --monitor <ID_REVISADO> --capture wgc-gpu --fixed-quality --pipeline --precise-pacing
```
Usar WGC ou WGC-GPU explicitamente, full guarded Windows com wgc-preview/input-preview; a feature input-preview fornece somente a verificação nativa de indicador neste modo read-only, não inicia input. Mantém perfil fixo v8, aprovação normal e seleção real. Snapshot/auto, adaptive/negotiated, guided/combined ou build incompatível rejeitados. Default anterior continua. Não converter isso em modo automático ainda.

RuntimePacer inicia sob demanda após primeiro grant autenticado compatível e stop check; DeadlineTimer privado (sem timer global, busy spin ou CUDA) mantém uma resposta oneshot associada a cada pedido e slice de até20ms. Espera absoluta monotônica, DemandGate e CapturePermit continuam autoridade de início, FPS e expiração. StopState transferido do indicador de espera/bind para o runtime ativo: checa desktop recebendo input/visibilidade e latch irreversível de pulse expirado/backward de1s em precise. Revalidar antes de criar source, capturar e publicar. Cancelar rede e grant antes de join do timer/native/codec. Guard sampled, não garantia atômica de lock/suspend.

Validação Windows PID24244 exit0: strict Clippy full/portable, 185 testes Rust regulares (151+26+1+6+1,25 ignorados por padrão), 33 Python; cinco testes nativos explícitos: native_runtime_pacer_preserves_gate_on_idle_cancel_and_low_fps (1fps, background 200ms, cancel, join); native_precise_pipeline_guard_latches_expired_ui_lease; native_deadline_wait_survives_cancelled_select_without_early_start; native_workspace_end_ack_loss_is_terminal; native_unified_workers_keep_independent_stops. Linux PID559370 exit0 strict Clippy e 166 testes (138+17+6+1+4,16 ignorados). Oito arquivos Rust com hashes iguais, checkout Linux limpo no commit funcional. CI 46284279373 inicialmente queued; consultar estado atual, 46283162194/46283259792 ainda em andamento na última observação. 46276833225/46276417279 success. Benchmark benchmarks/desktop-runtime-precise-pacing-20261129.txt. Não houve build Release exato desta revisão nem sessão física completa; candidatos anteriores preservados.

## 5. Métricas de referência e limites

- Diagnóstico WGC/QUIC com janela gerada (revisão 844c0bc, binary SHA256 bd07a826f3080a1036032183b2f5f0fbaaa38294e51ca1c54315a9215dd37c68, cópia Windows dist/desktop-private-pacing-diagnostic-20261129/intralink.exe): mesmos 1200 registros por execução, ordem NATIVE/TOKIO/TOKIO/NATIVE; native 55.53/55.86 vs Tokio 47.62/49.39 FPS de decodes alterados, média55.695 vs48.505 (+14.8%). Start lateness p95 native0.639/0.660 vs7.081/6.913ms; cadence p50 native17.109/17.112 vs19.614/19.045ms. Native mínimo43 em segundo completo, pico59; age p50 ~34ms, sem redução uniforme. Não é apresentação física, WAN ou 60 sustentado. Novo runtime ainda não foi medido em sessão física.
- Teste LAN real entre Windows/Linux com fixture gerada anterior: 60 quadros FHD,124416000 pixels,45276 bytes,15 registros de input em memória, duas liberações após input-drop, p50 ACK10.646ms p95/p99 61.977ms. Vídeo independente continuou. Não é captura física nem controle de periféricos reais. Segundo Windows na outra sub-rede apresentou timeout bilateral; causa não determinada. Sem alterações de rede. Não há origem HTTPS Iroh confiável fornecida.
- Benchmark denso anterior e sparse são workloads distintos. Compare sempre mesmo binário/perfil/cena/ordem, contabilize repeats/no-update, decodes alterados, segundos completos, frame age e p50/p95/p99; não confundir records, decode, render submission e apresentação real. Meça recursos CPU/GPU/RAM/rede efetivamente; não invente utilização.

## 6. Candidatos preservados

Último par de candidatos verificados é revisão abfd1ab9fb694b5e3207bb4a0269c8f3a12fd46c, v0.22.0. Ambos não assinados, não são produção.
- Windows D:\IntraLink\dist\desktop-persistent-jpeg-windows-20261129\intralink-0.22.0-windows-x64-abfd1ab9fb69-candidate.zip, 8341312 bytes, SHA256 af9b40cd1958c68138d322808f491fd673a42a733bb0178efc9150577b23a911, binary SHA256 3bd5f515c7649f802c38c855755226b76bdd02d1566f8ffeaeca58f55c34bf63, 630 verified payloads, 326 dependencies.
- Linux $HOME/IntraLink-candidates/desktop-persistent-jpeg-20261129/package/intralink-0.22.0-linux-x64-x11-input-abfd1ab9fb69-candidate.tar.gz, 8892870 bytes, SHA256 87aad5e8cdbbb3769200a9353f2d03b7e8ba812fc15722e8456d0e06dfbb8884, binary SHA256 2708f3db6fcd5a208b53f518cc94375e9316201ffb235ab41332cc582f43ba72, 717 verified payloads, 382 dependencies, ldd sem dependência ausente. Revisão legal enum-assoc 1.4.2 e drm-fourcc 2.2.0 pendente; signing e qualificação física pendentes. Não sobrescrever artefatos anteriores.

## 7. Prioridades de execução

1. Conferir HEAD/origin/main, CI, instruções, estado dos computadores e hashes. Gerar builds Release e candidatos exatos da revisão nova (ou HEAD real após mudanças), verificar manifestos/inventário/hashes, sem publicar produção.
2. Qualificar sessão real fixed WGC LAN com operador: dois candidatos compatíveis, perfil de teste e autorização local real, mesma cena gerada sem conteúdo pessoal, comparar Tokio/precise com captura, codificação, rede, decode, apresentação e recursos. Testar idle, baixa frequência, background, cancelamento, stop local, minimize, lock/suspend/return, foco, mudança de geometria, falha de timer e desconexão. Não acionar lock/suspend, periféricos pessoais ou consentimento sem proprietário. Se não disponível, implemente harness de fonte gerada isolada usando os componentes reais; não contorne autorização.
3. Só após evidências, considerar padrão native/admissão dinâmica e integrar temporização ao produtor guided/adaptive/bound combinado (distinto do fixed v8). Manter UX sem terminal, status real, recuperação e revisões simples. Evitar duas políticas conflitantes de pacing. Preservar deadline monotônico, grants, stop e watchdogs; sem loops ocupados ou alteração de resolução global.
4. Otimizar WGC map/readback e publicação, encoder/decoder e política de orçamento por coorte, usando diagnósticos comparáveis. Medir e refinar 1080p60 sustentados em conteúdo dinâmico, cena estática, perdas e latência, preservando 4:4:4/qualidade e CPU path. Não trocar codec ou reduzir qualidade silenciosamente.
5. Pairing bilateral físico Windows/Linux na mesma LAN; depois Windows/Windows em rede autorizada alcançável ou Iroh origin confiável. Qualificar screen-only/input-only/both, F12, release ACK, duas ordens de stop, mudança de owner, mixed DPI/monitor, 2 até 8 CLIENTs. Proteger as sessões reais. WAN exige caminho direto verificado, sem relay silencioso.
6. Continuar Wayland com portal oficial/PipeWire, macOS ScreenCaptureKit e APIs oficiais, iOS permitido; não alegar suporte não comprovado. Android indisponível, não tocar. Concluir assinatura e legal review quando autorizado.

## 8. Ambiente e comandos úteis

Windows principal DESKTOP-54A9GFC, 192.168.1.151 (verificar atual), repo D:\IntraLink, target D:\IntraLink-validation-v020\target. Windows secundário DESKTOP-453E44T, 192.168.31.160 na última observação, outra sub-rede. Linux ProLiant-DL380p-Gen8 192.168.1.152 na última observação, checkout de qualificação $HOME/IntraLink-guided-pairing-qualification-20261129, target $HOME/IntraLink-qualification-pinned-target, Rust 1.96.0, sysroot $HOME/IntraLink-qualification-sysroot-20261128/root; usar PATH, PKG_CONFIG_PATH, LIBRARY_PATH, LD_LIBRARY_PATH, BINDGEN_EXTRA_CLANG_ARGS conforme BUILD-VALIDATION/handoffs existentes. Conferir disponíveis, não alterar sistemas de terceiros ou testar Android.

Windows (PowerShell, no repo):
```powershell
git status -sb
git log -5 --oneline
git ls-remote origin refs/heads/main
gh run list --limit 5 --json databaseId,headSha,status,conclusion
$env:CARGO_TARGET_DIR='D:\IntraLink-validation-v020\target'
cargo fmt --all -- --check
cargo clippy --locked -p intralink --features desktop-preview --all-targets -- -D warnings
cargo clippy --locked -p intralink --features wgc-preview,jpeg-simd,jpeg-parallel,resource-monitor,input-preview --all-targets -- -D warnings
cargo test --locked -p intralink --features wgc-preview,jpeg-simd,jpeg-parallel,resource-monitor,input-preview
python -B -m unittest discover -s tools -p 'test_*.py'
cargo build --locked --release -p intralink --no-default-features --features wgc-preview,jpeg-simd,jpeg-parallel,resource-monitor,input-preview
```
Executar testes nativos explícitos relevantes com --ignored --nocapture, conferir exit code. Use desktop-profile-check --pipeline --pipeline-records 1200 com/sem --precise-pacing; --visual e --encoder. Diagnósticos usam janela gerada e loopback autenticado. Não confundir com sessão real. Linux: feature desktop-preview,input-x11-preview,jpeg-simd,jpeg-parallel,resource-monitor, mesma política --locked/strict. Testes Xvfb autenticados apenas em display de teste isolado. Release com --no-default-features. Use tools/release_inventory.py, package_desktop_candidate.py, verify_desktop_candidate.py conforme --help e docs, ldd do binário exato para Linux, verificar arquivo e revision, jamais sobrescrever candidatos.

Ao encerrar ciclo: documentação e benchmark reproduzíveis, hashes dos fontes/binários, commits publicados, árvore limpa, CI observado, próximos bloqueios precisos. Gere super prompt atualizado para outro modelo. Se infraestrutura/consentimento faltar, continue o que for possível e registre o bloqueio. Nunca declare o sistema pronto para produção só por passar em fixtures.

Comece pela qualificação do novo modo fixed WGC opt-in e candidatos exatos, sem recomeçar o projeto.

**IntraLink — One workspace. Your devices. Direct, authenticated connections.**
