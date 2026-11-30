# SUPER PROMPT — CONTINUIDADE LAN / ALTA FIDELIDADE / RECUPERAÇÃO V15
Data: 2026-11-30. Branch: qualification/tile-recycle-20261130.
Esta branch continua uma qualificação experimental, não uma promoção para main.
## Missão e ambiente
Trabalhe efetivamente no IntraLink através do Remote Desktop Commander no Windows i9.
Repositório permanente: D:\IntraLink. Worktree de qualificação: D:\IntraLink-tile-recycle-qualification-20261130.
Linux autorizado: ~/IntraLink-tile-recycle-qualification-20261130. Windows i9 e Linux partilham a LAN; o segundo Windows RTX 3090 está em outra sub-rede e foi usado para benchmarks externos.
Confirme novamente dispositivos, IPs, interfaces, worktrees, HEAD, estado remoto, CI e alterações locais. Não use reset, checkout destrutivo, clean, stash global, force-push ou merge não autorizado.
Preserve main em 47823624a906719ce049e00065ad2f95502223fa e a alteração local pré-existente em crates/intralink-core/src/media/compact.rs, além de todos os candidatos anteriores. Não trate hashes históricos como HEAD atual sem verificar.
Leia integralmente este documento, docs/HANDOFF.md (em blocos completos; confirme cobertura), docs/SUPER_PROMPT_CONTINUIDADE_TILE_RECYCLE_TEMPORAL_20261130.md, benchmarks/desktop-tile-recycle-20261130.txt, benchmarks/desktop-lan-hifi-v15-20261130.txt e benchmarks/temporal-dense-hifi-20261130.json.
## Base publicada e trabalho realizado
HEAD de entrada e046eee4934e905719401cdca04c6d665fa7181d; funcional anterior 434ae9ec7bfd8ead0f9930f4c5878f7e5d336deb.
Commits novos de código/benchmark (publicados):
- 6586cccaeb9d9aa4ee988a5d2348b398067b74de — geometry epoch feature gates, elimina unused dimensions quando input nativo desabilitado.
- 1cd5beac5a4db5a29a6bd619449cec12caf29a6d — contextos de erro QUIC por estágio, regressão de oito superfícies, autoridade experimental do sender v15.
- 831903531907069835c2f58117dedbced2be98cf — matriz externa H264 e JSON bruto.
O HEAD de documentação posterior deve ser obtido com git ls-remote; não confundir HEAD documental com commit funcional.
CI anterior 46391811320 falhou em Clippy devido à configuração sem input; nova CI 46406208763 foi disparada para 8319035. Verifique o resultado real.
## Prioridade 1 — restabelecer LAN, sem esconder o problema
O probe mínimo autenticado, com identidades efêmeras trocadas explicitamente, falhou nas duas direções entre Windows 192.168.1.134 e Linux 192.168.1.152, porta 45940. Os endereços são históricos: reconfirme-os. Windows base expirou no handshake QUIC; ambos os hosts expiraram aguardando conexão. Falha anterior a mídia, sem causa raiz comprovada. Controle UDP independente na porta 45952: 36 datagramas enviados e zero recebidos em cada ponta; ping 2/2 perdidos nas duas direções; vizinhança Windows Wi-Fi Unreachable e Linux eno3 FAILED. Isto demonstra falha de alcance/vizinhança fora do codec e do QUIC, não identifica sozinho qual equipamento/política a causa.
Diagnostique transporte/roteamento real com sondagens restritas, tráfego sintético, interface, perfil, vizinhança, sockets, contadores e, apenas se permitido, captura filtrada de pacotes do teste próprio. Não altere firewall, redes, rotas, roteador, serviços ou privilégios sem autorização específica; não desligue proteção; não introduza relay, descoberta pública ou fallback de protocolo para mascarar falhas.
Os novos contextos em transport desktop.rs, desktop/viewer.rs e lib.rs distinguem accept, handshake, control, binding, perfil, canal paralelo, header/payload, ACK e FIN. Não modificam wire ou deadlines.
Depois de probe mínimo passar nas duas direções, rode os testes LAN reais do benchmark anterior (24 casos, 1440 registros por matriz conforme fixture) e compare fingerprints completos, ACK, RTT, CPU/RSS, payload e perdas. Não use loopback como evidência física.
## Prioridade 2 — codecs temporais de alta fidelidade
tools/temporal_dense_compare.py --high-fidelity compara H264 NVENC e x264, 4:2:0 32 Mbit/s e 4:4:4 16/32/64 Mbit/s, mesmos 60 quadros RGB 1920x1080. Valida contagem, perfil e pixel format efetivos, digest de fonte, PSNR RGB/canais e MAE; sem dependência runtime.
RTX3090: melhor NVENC 4:4:4 64M = 22.378466 dB e 10,200,014 bytes; JPEG Q75 anterior = 29.422 dB, 31,034,970 bytes; nenhum perfil testado igualou fidelidade do JPEG. NVENC 4:4:4 16M e 32M excederam nominal pelos bytes reais; não confunda taxa solicitada com taxa medida. Não promova nenhum H264 externo.
Investigue melhores perfis, custo, color matrix/range e métricas RGB/estruturais por fase, incluindo texto/movimento. Compare lossless/near-lossless, 4:4:4 com bitrate efetivo, HEVC/AV1 se disponíveis e já autorizados, sem adicionar runtime, DLL ou dependência padrão automaticamente. Registre versão, opções, hardware, hashes e falhas. Não introduza o codec em produção antes de equivalência, capacidade negociada, interoperabilidade e autorização.
## Prioridade 3 — reciclagem integral de superfícies
O novo teste eight_independent_surfaces_preserve_snapshots_across_density_boundaries compara oito superfícies 540p, seis densidades inclusive half-grid e full-grid, com referência pixel a pixel e snapshots retidos. Core Windows/Linux 156 passed, 1 ignored (benchmark). É regressão lógica, não oito janelas nativas.
Repita A/B isolado original, depois 1080p sustentado e concorrência real, snapshots retidos, resize, erro, stop, invalidação, alloc/copy counts e peak RSS. Exerça geometria de borda, stale sequence, updates genéricos, stride, lossless. Preserve propriedade e imutabilidade das superfícies e stop-order.
## Prioridade 4 — v15 sem alterar v14
Novo crates/intralink-transport/src/recovery_v15.rs, feature lan-fixture: SendWindow local experimental, guarda payload original e controla um orçamento comum, repair mask canônica, uma recuperação por record, retirement irrevogável, deadline, ACK ordenado, epoch/keyframe barrier. Três testes específicos passaram no i9, incluindo cooperação com Window v5, não com canal v15 físico.
Leia o código real e confirme nomes/API. Não anunciar ALPN v15 ou integrar wire antes da revisão de ameaças, compatibilidade e testes. Complemente adversarial tests e simulador com falha seletiva, timeout, stale/duplicate/invalid ACK, orçamento por sessão, concorrência, cancelamento e recuperação exata. Só depois negociar novo protocolo opt-in e realizar prova QUIC física com media fixture.
## Prioridade 5 — 1080p60 sustentado
Meta: pelo menos 1200 registros, workload estático/local/denso, contagem de quadros alterados e repeats separada, fingerprint exato, consumo real, CPU/GPU, RTT, p95/p99, dropped/duplicated, pacing e segundos completos. Teste capturador nativo autorizado, viewer e dispositivos físicos separadamente dos ensaios externos.
Não declare 60 FPS com 60 frames em arquivo, render loopback, taxa nominal ou simples benchmark de codificação. Histórico loopback local ~56.4 FPS e denso ~26-27 FPS; LAN não validada. Preserve limites, créditos, consentimento, stop-order e separação input/mídia.
## Gates e entrega
Rust 1.96.0 fixado. cargo fmt --all -- --check; Clippy --locked e -D warnings; core, transport lan-fixture, desktop-preview scalar e combinações reais Windows/Linux; CI Rust checks; build Release/candidate/version/help após gates. Cargo.lock intacto salvo necessidade justificada. Não desabilite testes nem ignore warning. Não execute comandos concorrentes que corrompam targets compartilhados.
Use somente subagentes realmente acessíveis. Nesta rodada não houve agente funcional: Codex CLI rejeitou gpt-6.2-astra e gpt-5.4; Claude CLI teve OAuth expirado. Paralelismo real ocorreu em três dispositivos. Não invente execução delegada.
Registre novos resultados brutos e limitações em benchmarks, atualize HANDOFF preservando histórico, crie próximo super prompt, faça commits pequenos e push normal somente nesta branch. Verifique remoto e estado local. Nunca prometa trabalho futuro ou confunda gate pendente com sucesso. Promoção de main somente após qualificação física e aprovação explícita.
