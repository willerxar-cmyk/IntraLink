# SUPER PROMPT — INTRALINK: ADAPTIVE WIRE, PROFILE EPOCHS E KVM UNIVERSAL

Continue efetivamente o IntraLink por Remote Desktop Commander, no
repositório permanente D:\IntraLink, branch main. Não reinicie, não
descarte implementações e não sobrescreva candidatos anteriores.

## Checkpoint verificável

HEAD publicado antes deste ciclo: 2540f81057fa83eb5b1fb8cbc0ddb41e07726488.
Commit funcional validado: 117f1939284427adffddd03d12d486b95beee238.
O commit documental posterior contém este arquivo. Antes de alterar
qualquer arquivo, verifique HEAD, origin/main, git status, diffs, logs,
workflows e dispositivos reais. Se houver commits posteriores, preserve-os
e use o estado mais recente verificado. Não presuma o HEAD documental.
Leia integralmente este documento e
docs/SUPER_PROMPT_CONTINUIDADE_WINDOW_20261129.md; siga as referências
anteriores, docs/STRIPED-TRANSPORT.md, docs/SECURITY.md,
docs/BUILD-VALIDATION.md, docs/HANDOFF.md, docs/TELEMETRY.md e
benchmarks/striped-wire-20261129.txt. Consulte documentação de arquitetura
e KVM/capture/codec/pairing pertinente antes de editar essas áreas.

## Estado real entregue

Feature lan-fixture: os cinco modos v1 foram preservados. ALPN separado
intralink/fixture/stripe-window/2 com quatro novos modos:
window, window-cutover, window-compact, window-compact-cutover.
Implementação stripe_window_wire.rs integra stripe_window.rs real:
duas conexões QUIC autenticadas, quatro registros em voo no total,
manifestos admitidos em ordem, fragmentos canônicos de 32 KiB em ordem
invertida entre registros, leitores concorrentes com fila limitada,
proprietário único de remontagem e ACK por commit ordenado. Retenção de
originais até recibos; bitmap único por registro só para fragmentos
ausentes atribuídos à secundária. Retirada definitiva da secundária,
recuperação na primária já autenticada. Falha primária, repetição de
pedido ou ACK perdido após publicação são terminais, sem replay
automático. Batch de 5 s, secundária 750 ms, sessão 45 s: limites
diagnósticos, não metas de vídeo. Quatro créditos fixos, até 8 MiB de
payload lógico para registros gerados, 2 MiB para Compact; memória
externa/QUIC e capacidade alocada não incluídas no high-water.

stripe_window_codec.rs: fonte RGB determinística 540p, Compact real
keyframe + deltas dependentes, staging e comparação independente de
todos os pixels antes de commit. Uma época fixa no wire, sem JPEG,
mudança de perfil ou live capture. stripe_path_metrics.rs: observações
Iroh por conexão/caminho limitadas, RTT, variação sucessiva de RTT,
cwnd, estimativa opcional, contadores QUIC e disponibilidade/retirada.
Não há política adaptativa de envio nem comprovação de NICs distintas.
Não confunda duas conexões com duas interfaces físicas.

Windows e Linux (Rust 1.96.0), fmt, Clippy estrito, 119 testes aprovados
e um ignorado por plataforma, cinco blobs idênticos, builds Release
separados, todos os nove modos loopback. Window-cutover 600 x 196608:
117964800 bytes exatos, 4 registros reparados / 393216 bytes e 300
registros posteriores só primária. Compact-cutover: 12 registros,
1216356 bytes codificados exatos, 4 reparados / 131072 bytes, todos
pixels verificados. Consulte benchmark para taxas e SHA256, sem
inferir FPS. LAN física tentativa Windows PID23980/Linux PID618747:
ambos exit1 por timeout accept/connect primário, depois de troca de
pins e barreira host-ready. Causa desconhecida; não houve transferência
v2 física. Candidatos antigos preservados; não houve build/promoção de
produto, desktop real, input OS, WAN ou Android.

## Prioridades ordenadas do próximo ciclo

1. Confirmar git/CI e disponibilidade real dos dispositivos. Repetir
   v2 LAN bilateral em rota explicitamente autorizada, com pasta e pins
   efêmeros novos, host-ready e deadline. Diagnosticar connect/accept
   usando somente evidências autorizadas e sem alterar firewall, rota,
   serviços ou abrir portas sem autorização. Preservar logs/exit code.
   Validar window e Compact normais/cutover em ambos os lados.
2. Evoluir seleção adaptativa real no fixture versionado. Usar deltas
   temporais monotônicos por caminho e lane, goodput de aplicação,
   RTT, variação, perdas e cwnd com capacidade opcional. Definir
   confiança, amostra mínima, histerese, limites e fallback primário;
   negociação explícita da atribuição/bitmap por batch antes de dados,
   não aceitar fragmentos fora do manifesto. Testes determinísticos
   de mudanças, perda/latência/assimetria e dados adversariais mais
   testes QUIC reais. Nunca declarar agregação de NICs sem prova de
   rotas independentes autorizadas. Verificar Iroh/noq e afinidade
   antes de mudar dependências ou política. Não expor IP/pins.
3. Refinar janela contínua sem barreiras desnecessárias, preservar
   limite global end-to-end e ownership único; reutilizar buffers,
   medir capacidade/RSS, CPU, goodput e latência de cauda. Deadline
   compatível com vídeo e detecção rápida de secundária, sem perder
   distinção de perda, conteúdo inválido e cancelamento. Testar
   fragmentos parciais, stale, duplicados conflitantes, manifests,
   replay, bitmap/End incorretos, ACK perdido, primária perdida,
   saturação e cancelamento. Não entregar conteúdo incompleto.
4. Integrar mudança negociada de época, geometria e codec com barreira,
   JPEG real e resync explícito keyframe; validar staging e referência
   sem regressão. Medir overhead do codec e confirmar que trabalho
   síncrono não viola deadline/stop. Sem promoção ao protocolo de
   produção antes de provas e revisão de segurança.
5. Continuar o pipeline gráfico Windows/Linux (WGC, staging, readback,
   decode/present, qualidade adaptativa) usando os checkpoints existentes.
   Testar workload com movimento contínuo e medir FPS RX/DEC/VIEW,
   latência fim-a-fim, CPU/GPU/RSS por longo período. Objetivo 1920x1080
   sustentado a 60 FPS reais; loopback de bytes e canvas gerado não
   comprovam apresentação física, motion-to-photon ou GPU latency.
6. Continuar KVM espacial e workspace até oito dispositivos:
   pareamento interativo, disposição espacial, mouse túnel, seleção,
   teclas/clipboard se autorizados, neutralização de input, stop,
   minimização/lock, reconnect, isolamento de sessões e thumbnails.
   Testar um, três e oito dispositivos reais quando disponíveis;
   distinguir testes unitários de qualificação física. Preservar
   consentimento, autorização e lifecycle. Android permanece indisponível,
   não simular nem declarar validação Android.
7. Continuar P2P WAN direto autenticado apenas com endpoints/HTTPS
   explícitos e aprovados. Descoberta não equivale a trust. Não abrir
   listeners, relay, rota, grants ou ampliar controle sem autorização.
   Sem WAN físico não declarar WAN qualificado.

## Regras de qualidade e entrega

Código/documentação UTF-8, sem mocks no caminho real, sem warnings,
sem supressão de diagnóstico, sem secrets/credenciais/hardcode de
endereços. Arquivos preferencialmente abaixo de 800 linhas; o fixture
principal ficou com 831 após separar testes, refatorar de forma
incremental se útil. Preserve todos os nove modos e candidatos existentes.
Rust 1.96.0, Cargo.lock preservado salvo justificativa e qualificação.
Valide cargo fmt --all -- --check, cargo clippy -p intralink-transport
--features lan-fixture --all-targets --locked -- -D warnings,
cargo test -p intralink-transport --features lan-fixture --locked,
cargo build -p intralink-transport --features lan-fixture --example
striped_media_acceptance --release --locked; repita gates completos nos
sistemas disponíveis. Confirme comandos/pacotes reais no repositório.
Teste separadamente fixture e produto; use diretórios únicos, hashes
SHA256, PIDs, exit codes, contagens exatas e evidências de ambos os lados.
Não substitua antigos candidatos, não invente métricas ou resultados.
Atualize changelog, docs de transporte/segurança/telemetria/validação/
handoff e benchmark. Crie commits pequenos, verificados, push normal
origin main somente após gates reais, confirme HEAD remoto e CI
observado (in_progress não equivale a success). Gere novo super prompt
ao concluir o próximo ciclo, com limitações, SHA e evidências reais.

IntraLink — One workspace. Your devices. Direct, authenticated connections.
