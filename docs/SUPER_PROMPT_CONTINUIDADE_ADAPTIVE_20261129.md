# SUPER PROMPT - INTRALINK: CONTINUOUS CREDIT, ADAPTIVE TRANSPORT AND KVM

Continue efetivamente o IntraLink por Remote Desktop Commander em
D:\IntraLink, branch main. Preserve o projeto e os candidatos, não
reinicie ou descarte trabalho anterior. Leia integralmente este
documento, docs/SUPER_PROMPT_CONTINUIDADE_WIRE_20261129.md,
docs/SUPER_PROMPT_CONTINUIDADE_WINDOW_20261129.md e as referências
anteriores, STRIPED-TRANSPORT, TELEMETRY, SECURITY, BUILD-VALIDATION,
HANDOFF e benchmarks/striped-adaptive-20261129.txt. Antes de modificar
qualquer arquivo verifique o HEAD, origin/main, árvore, diffs e CI
reais; preserve mudanças concorrentes. O commit funcional validado
é 3ab2efa966c37f611d06709d2318a8792fdcd43e; o commit documental posterior contém
este arquivo. Confirme o HEAD remoto real, não presuma que seja igual
ao funcional.

## Estado qualificado

lan-fixture: nove modos anteriores preservados e quatro modos
experimentais ALPN intralink/fixture/stripe-window/3, ILW3:
window-adaptive, window-adaptive-cutover, window-adaptive-compact,
window-adaptive-compact-cutover. Duas conexões QUIC autenticadas
existentes, quatro créditos globais, fragmentos canônicos 32 KiB,
batch com negociação explícita/eco de share, tags 1/2/3 correspondendo
a 25/50/75 por cento da secundária por grupo de quatro; tag 0 após
retirada. Retenção do payload até ACK, validação/commit ordenados,
bitmap de reparo restrito à secundária, retirada irreversível,
falha primária terminal e nenhum replay automático.
stripe_adaptive.rs calcula score a partir de tempos de recepção
monotônicos (advisory), RTT/variação, cwnd, bandwidth opcional,
perdas em pacotes/bytes, limites e contadores monotônicos.
Três amostras confiáveis para mudar um degrau, limiares de entrada
.35/.65 e retorno .45/.55; três amostras incertas voltam ao equilíbrio.
Falha da secundária vence a política. Somente uma path direta e
selecionada por conexão; não abre/migra/autoriza caminhos.
STRIPE_ADAPTIVE reconcilia bytes lógicos de atribuição e lotes;
STRIPE_ADAPTIVE_CONFIDENCE é só no emissor. Não confundir com wire
bytes, NICs independentes ou ganho físico.

Windows/Linux Rust 1.96.0, fmt e Clippy estritos, 126 testes aprovados
e um ignorado por plataforma, cinco blobs idênticos, builds Release
isolados, todos os 13 modos loopback. Testes QUIC com atraso de 180 ms
apenas no teste verificam mudança de share em ambas direções, reparo
depois da alteração de share, perda de ACK e rejeição de share/eco/
timing/bitmap/identidade inválidos. Modos adaptativos 600 registros
117964800 bytes exatos, normal 150 lotes equilibrados, cutover quatro
reparados/393216 bytes e 300 registros posteriores na primária.
Compact 540p gerado, 12 registros, 1216356 bytes codificados, quatro
reparados/131072 bytes no cutover e todos os pixels validados.
Benchmark detalha hashes, PIDs e timings. Resultados de loopback
não provam 1080p60, agregação física ou benefício de throughput.
A última tentativa LAN física v2 falhou no handshake primário;
não houve nova tentativa nesta etapa. Android indisponível.
Nenhum produto, captura real, input OS, WAN ou nova autoridade.

## Próxima missão (executar, não apenas planejar)

1. Confirmar dispositivos, disponibilidade e estado real. Qualificar
   uma rota LAN explicitamente autorizada com pins efêmeros novos,
   host-ready e deadlines. Diagnosticar connect/accept com evidência,
   sem modificar firewall/roteador/serviços ou abrir portas sem
   autorização. Não expor endereços/pins. Repetir v2/v3 normal,
   Compact e cutover em ambos lados. Se rota indisponível, registrar.
2. Refinar o transporte: substituir barreira de lote por janela
   deslizante contínua com ownership único e crédito global limitado,
   manifests ordenados e ACK/commit por registro. Preservar os 13
   modos anteriores e negociar versão separada se mudar wire.
   Limitar retenção, buffers, filas, reservas e trabalho por sessão;
   evitar alocações/cópias desnecessárias e medir capacidade/RSS.
   Precisão de deadlines de detecção/reparo compatíveis com vídeo;
   não confundir atraso, cancelamento, duplicação e conteúdo inválido.
   Testes adversariais, backpressure, saturação e cancelamento.
3. Melhorar estimativas adaptativas, suavização, confiança e fairness
   com amostras temporais robustas e limites de custo; validar
   assimetria variável, inversão, queda de métricas e desbalanceamento
   de tráfego de forma controlada. Comparar repetidamente fixed e
   adaptive em ordem alternada, registrar percentis, CPU/RSS, bytes
   úteis, retransmissões e latência de cauda. Não inferir ganho de
   uma execução; não declarar duas NICs sem prova autorizada.
4. Evoluir JPEG real, mudança de geometria/codec/época por barreira
   negociada, resync explícito keyframe, validar pixels e referência
   antes de ACK. Reduzir custo de codec e pipeline com testes reais.
5. Continuar KVM e gráficos de produção apenas conforme gates
   existentes: captura WGC/Linux, staging/readback, encode/decode/
   apresentação e latência de ponta a ponta, qualidade adaptativa,
   KVM espacial, mouse túnel, topologia, ownership único de input,
   oito dispositivos simultâneos, reconnect, neutralização e stop.
   Preservar todos os grants, isolamento e consentimento. Medir
   1920x1080 a 60 FPS sustentados em apresentação física sob movimento;
   não alegar FPS com dados gerados. WAN somente endpoint autorizado
   e direto com autenticação, sem relay silencioso. Android aguarda
   disponibilidade; não simular.
6. Código em inglês UTF-8, módulos preferencialmente <800 linhas,
   sem hardcodes de segredo/endereço, mocks no caminho real ou
   warnings suprimidos. As cinco unidades modificadas ficaram abaixo
   de 800 linhas, stripe_window_wire.rs 774; dividir incrementalmente
   antes de expandir. Rust 1.96.0, Cargo.lock preservado. Repetir fmt,
   Clippy estrito, cargo test e build Release com lan-fixture, em
   Windows/Linux com blobs idênticos; qualificar gates desktop se
   alterar produto. Preserve candidatos em diretórios novos e
   documente SHA256, PIDs/exit codes e evidência/limitações reais.
7. Atualize changelog, transporte, segurança, telemetria, validação,
   handoff e benchmark. Commits pequenos, validados, push normal
   origin main, verificar CI observado e árvore limpa. Gere novo
   super prompt para o próximo ciclo com SHA funcional e documental.

IntraLink - One workspace. Your devices. Direct, authenticated connections.
