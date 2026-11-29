# SUPER PROMPT - INTRALINK: CONTINUOUS ADAPTIVE MEDIA AND UNIVERSAL KVM

Continue efetivamente o IntraLink por Remote Desktop Commander no
repositório permanente D:\IntraLink, branch main. Preserve todo o
projeto e os candidatos anteriores, não reinicie nem descarte mudanças.
Leia integralmente este arquivo, docs/SUPER_PROMPT_CONTINUIDADE_ADAPTIVE_20261129.md,
docs/SUPER_PROMPT_CONTINUIDADE_WIRE_20261129.md, as referências anteriores,
docs/STRIPED-TRANSPORT.md, docs/TELEMETRY.md, docs/SECURITY.md,
docs/BUILD-VALIDATION.md, docs/HANDOFF.md e
benchmarks/striped-sliding-20261129.txt. Antes de editar, confira HEAD,
origin/main, status/diffs, histórico e CI real, preservando mudanças
concorrentes. Commit funcional validado 85e1f296714d3e6342fa57ba373655ff0fb4a86b.
O HEAD documental posterior contém este documento; confirme-o no Git.
A CI anterior 46307228030 terminou com sucesso.

## Estado implementado e comprovado

Quatro novos modos isolados no ALPN intralink/fixture/stripe-window/4,
ILW4: window-sliding, window-sliding-cutover, window-sliding-compact,
window-sliding-compact-cutover. Os 13 modos anteriores e ALPNs de
produção preservados. Janela de quatro créditos globais, reposição
contínua a cada ACK sem esperar lote completo. Após handshake pinado
peer/group/lane, cada registro recebe stream bidirecional primária
e unidirecional secundária quando ativa; manifesto/lane-state e eco
exatos, binding por stream, fragmentos 32 KiB canônicos, pares na
primária e ímpares na secundária. Workers limitados por JoinSet,
buffers reservados/desanexados na Window, sem cópia integral adicional,
preenchimento direto de regiões disjuntas e bitmap de cobertura.
Pedido de repair por registro com FIN, restrito aos fragmentos
ausentes da secundária. Reparo no mesmo stream primário, sem repetir
fragmentos íntegros. Secundária retirada definitivamente, primária
perdida ou ACK ambíguo terminal. Commits e ACKs em ordem no único
owner, mesmo quando workers posteriores terminam antes. Buffers
reutilizados depois de confirmação/commit, RGB Compact reutiliza
duas alocações. Deadline absoluto de 5 s/registro, 750 ms secundária,
45 s sessão (diagnóstico, não meta interativa). Cancelamento aborta
workers e testes verificam Drop; não há nova autorização.
V4 usa share fixa; v3 adapta 25/50/75 com histerese, mas ainda em
lotes. Não aplicar deltas de contadores sobrepostos como amostras
independentes.

Windows e Linux Rust 1.96.0, fmt e Clippy estritos, 134 testes passam
e um ignorado por plataforma, nove blobs idênticos. Builds Release,
17 modos loopback, comparação alternada e stress 1200 x 196608 e
128 x 2097152 (256 MiB), quatro créditos, 1196/124 reuses.
Testes de codec real 540p, dependência base/delta, perda/truncamento
real de secundária preservando fragmento íntegro (só 32 KiB reparados),
ordem, malformed admission/bindings/ACK/End, primary loss, lost ACK,
cancelamento e deadlines. Em LAN física previamente autorizada
Windows/Linux, quatro cutovers completados: v4 240 registros
47185920 bytes, 98304 bytes recuperados, 120 primary-only;
v4 Compact 24 registros 2231592 bytes e todos os pixels validados,
32768 recuperados, 12 primary-only; v3 e v2 240 cada, 393216
recuperados, 120 primary-only. Não deduza equivalência de fault
placement: v2/v3 cutover ocorre no lote e v4 no registro.
A causa da falha anterior de LAN permanece desconhecida.
Nenhuma mudança de rede, firewall, captura/input, WAN ou Android.
Benchmark contém métricas, SHA256, PIDs e limites. A CI posterior
deve ser verificada no GitHub. Não declare 1080p60 nem NICs distintas.

## Prioridades próximas (executar, não apenas planejar)

1. Auditar o estado real, CI e máquinas. Repetir LAN v2/v3/v4 normal
   e Compact onde autorizado, mantendo pins efêmeros/host-ready
   e sem expor endereços. Não alterar firewall, rota ou serviços.
   Ampliar a matriz física sob perda/assimetria controlada somente
   com autorização, registrar condições, exits, erros e métricas.
2. Refinar v4: sobrepor admission/echo com o envio mantendo janela
   única e owner; atualmente ainda existe round-trip de admission
   por registro. Verificar backpressure, uso de streams/QUIC limits,
   isolamento e recuperação sob falhas múltiplas. Medir CPU/GPU/RSS,
   peak capacity e buffers internos, p50/p95/p99 de latência de
   transporte e custo de geração/codec; deadlines interativos
   precisam de orçamento por fase, não confundir com 5 s e 750 ms.
   Fortalecer cancelamento de trabalhos e drain de erros, sem
   ampliar créditos ou ocultar perda de recibo.
3. Combinar janela contínua e adaptação em nova versão isolada.
   Amostragem por intervalos monotônicos não sobrepostos e
   contadores confiáveis, distinguir goodput de app e QUIC,
   suavização/histerese/fairness e limites. Negociar share por
   manifest antes de dados e validar bitmap. Medir alteração
   reversível de assimetria, ausência de amostras, route failure
   e retorno ao equilíbrio. Provar autorização de NICs diferentes
   antes de alegar agregação; nunca abrir caminhos automaticamente.
4. JPEG real, mudança de geometria/codec/época por barreira
   explícita e resync por keyframe, rejeitar referência inválida
   antes de publicação, manter codec Compact e verificação de
   pixels. Reduzir alocação, custo de decode/present e cauda.
5. Continuar pipeline gráfico Windows/Linux (WGC e staging,
   readback, encode, decode, native present) e KVM espacial:
   topologia proporcional, mouse túnel, pareamento intuitivo,
   ownership de input único e release/End confirmado, stop,
   reconnect, multi-monitor e até oito dispositivos reais. Testar
   1080p60 sustentado sob movimento e medir RX/DEC/VIEW, frame
   age, CPU/GPU/RSS e latência ponta-a-ponta; dados gerados não
   provam FPS físico. WAN só com origem HTTPS confiável e rota
   direta autorizada, autenticação pinada e sem relay silencioso.
   Não capturar tela pessoal nem injetar input sem consentimento
   visível. Android indisponível, não alterar ou simular.
6. Código inglês UTF-8, módulos <800 linhas quando possível.
   stripe_sliding.rs e stripe_window_wire.rs estão em 777 linhas,
   dividir antes de expandir. Sem warnings, mocks reais, hardcode
   de segredos, supressão de diagnóstico ou dependências
   injustificadas. Rust 1.96.0, Cargo.lock preservado. Executar
   cargo fmt --all -- --check, cargo clippy --locked -p
   intralink-transport --features lan-fixture --all-targets --
   -D warnings, cargo test --locked -p intralink-transport
   --features lan-fixture, cargo build --locked --release -p
   intralink-transport --features lan-fixture --example
   striped_media_acceptance. Windows target D:\IntraLink-validation-v020\target;
   Linux checkout $HOME/IntraLink-guided-pairing-qualification-20261129,
   target $HOME/IntraLink-qualification-pinned-target. Verificar
   blobs exatos e gates em ambos. Preserve artefatos, não confundir
   fixture com candidato de produto, valide gates desktop quando
   alterar produto. Assinatura/revisão legal/aceitação física ainda
   requeridas para promoção.
7. Atualizar CHANGELOG, STRIPED-TRANSPORT, TELEMETRY, SECURITY,
   BUILD-VALIDATION, HANDOFF e benchmark. Commits pequenos e
   validados, push normal origin main, verificar árvore, HEAD
   remoto e CI observado, novo super prompt ao encerrar. Registre
   resultados, bloqueios, PIDs, hashes e limites reais; não invente
   métricas ou prometa trabalho futuro.

IntraLink - One workspace. Your devices. Direct, authenticated connections.
