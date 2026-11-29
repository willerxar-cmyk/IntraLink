# MISSÃO — INTRALINK: ADMISSÃO PARALELA, JPEG E KVM REAL

Continue efetivamente o desenvolvimento no repositório permanente
D:\IntraLink, branch main, pelo Remote Desktop Commander. Não reinicie,
não substitua candidatos nem alterações de outras sessões. Verifique
HEAD local/remoto, status, locks, processos e dispositivos antes de editar.
O último commit funcional deste ciclo é
29f5fc222e09f0386f728ec5ae493db8dce8261f.
O HEAD de documentação posterior deve ser conferido com git ls-remote;
não use este SHA como ordem de reset.

## Contexto obrigatório

Leia integralmente este documento, docs/HANDOFF.md,
docs/SUPER_PROMPT_CONTINUIDADE_CONTINUOUS_ADAPTIVE_20261129.md,
docs/STRIPED-TRANSPORT.md, docs/ADAPTIVE-MEDIA.md,
docs/ORDERED-PIPELINE.md, docs/STAGED-READBACK.md, docs/SECURITY.md,
docs/TELEMETRY.md, docs/BUILD-VALIDATION.md e o relatório
benchmarks/striped-parallel-admission-20261129.txt.
Consulte os documentos específicos de KVM espacial, pareamento e
sessões nativas no repositório antes de alterar esses subsistemas.

## Estado comprovado

- v4/v5 agora estabelecem bindings primário/secundário concorrentemente
  DEPOIS do echo exato do manifesto, sem alterar bytes, ALPN, máscaras
  imutáveis, owner, créditos (quatro) ou regras de repair. Não houve
  eliminação do RTT obrigatório do echo. Não há promoção a produção.
- STRIPE_ADMISSION: percentis p50/p95/p99/max locais. No host exclui
  geração de payload; no viewer inclui espera por manifesto. Não é RTT
  nem frame age. A política v5 FIN-inclusive não mudou.
- Caminho desktop de produção: drain de ACKs antes da demanda, após
  espera por crédito e antes de pacing; preserva pressão de janela cheia
  em foreground, neutraliza adaptação por throttling background conforme
  prioridade mais recente; falha terminal em recibo inválido/fechamento.
  Pipeline fixo de duas demandas usa o mesmo drain, sem expandir crédito.
- Regressão JPEG com Encoder/Decoder reais, QUIC autenticado bounded v12,
  33 quadros gerados 1080p→720p→1080p; checa perfil, ordem, dimensões,
  cores dentro de tolerância JPEG e decodificação antes do ACK. Não é
  captura nativa, não é teste de FPS, não usa stripe.
- Windows/Linux: 143 testes de transporte pass, um ignored em cada,
  fmt e Clippy estrito, build Release e 35 cenários em cada plataforma
  (21 modos, 12 comparações alternadas, dois stress).
- Windows/Linux app: 191/172 pass, 25/16 ignored, Clippy estrito.
  Linux requer o sysroot local pré-existente; sem instalação global.
- LAN privada autorizada mista: Windows novo host/Linux antigo viewer,
  240 registros gerados, 45 MiB, repair de 96 KiB; Windows antigo host/
  Linux novo viewer, 24 registros Compact decodificados, repair de 32 KiB.
  Ambos endpoints exit0; nenhuma mudança de share em nenhum teste.
- Medianas geradas v5 Windows 183.516→197.516 MiB/s; Linux
  59.957→61.675 MiB/s. Compact 22.009→22.784 e 5.523→5.517 MiB/s.
  Amostra pequena, sem prova de ganho geral. CPU/RSS amostrados no
  relatório; não são medições de GPU ou pico exato.
- Consulte o final do relatório para builds e diagnóstico gráfico
  adicionais, hashes, falhas e resultados. Não confunda candidatos
  de diagnóstico com release empacotado ou aprovação física.

## Prioridades de implementação (não parar no fixture)

1. Produto real primeiro: mapear CaptureRequest/ordered pipeline,
   Decoder, ViewProtocol, consentimento e lanes autenticadas. Definir
   transporte de mídia compartilhado com fronteiras de responsabilidade
   claras; extrair apenas mecanismos úteis e testados do fixture.
   Implementar um adaptador de mídia experimental explícito, opt-in,
   sem fallback silencioso nem alteração dos ALPNs existentes. Começar
   com JPEG real e frames completos, testes adversariais; integrar
   ao runtime com autorização já existente antes de acrescentar delta.
2. Projetar redução efetiva de round-trips de admissão em uma versão
   separada: reserva global pré-autorizada, manifesto e binding
   autenticados por sessão/lane/registro/época, confirmação ordenada,
   crédito único, payload nunca publicado antes de validação completa.
   Provar que perda, atraso, truncamento, duplicação, replay, reorder,
   stream inválido e cancelamento não geram crédito extra, publicação
   parcial, deadlock ou fuga de tarefas. Testes old/new e novos ALPNs.
3. Geometria/codec/época: barreiras explícitas, rejeitar fragmentos de
   época obsoleta, ACK antes de liberar buffer, troca apenas negociada,
   keyframe obrigatório após quebra de referência ou mudança de perfil,
   resync sem reaproveitar canvas corrompido. Verificar JPEG real e
   Compact/Tiles, limites de pixels/bytes/CPU/memória; testes de troca
   com lane interrompida e de recuperação após falha.
4. Calibrar v5: separar tempo até último fragmento de FIN e scheduling,
   manter validação FIN, amostras monotônicas não sobrepostas, confidence,
   hysteresis, warmup, fallback, retirada de lane. Testar inversão,
   assimetria dinâmica, perda/reorder, evitar atribuição de contadores
   QUIC sobrepostos a registros. Comparar v3/v4/v5/novo alternadamente,
   mais repetições, intervalos de dispersão, CPU, RSS e latência p50/95/99.
   Não promover por melhora pontual de loopback.
5. Pipeline gráfico: comparar WGC síncrono/staged e precise pacing com
   carga controlada, manter deadlines, buffers limitados, ownership,
   cancelamento e ordem. Medir captura, GPU readback/escala, encode,
   transporte, decode, apresentação e frame age separadamente. Testes
   gerados locais não provam captura/presentação remotas. Para 1080p60
   sustentado, qualificar movimento, duração longa, piores segundos,
   perdas, estabilidade e CPU/GPU/RSS em hardware real, sem esconder
   regressões nem degradar qualidade para inflar FPS. Não exigir CUDA.
6. KVM espacial, mouse túnel, topologia proporcional, pareamento
   interativo, isolamento entre dispositivos, ownership/release de
   teclas e botões, stop/lock/reconnect, múltiplos monitores e até oito
   dispositivos reais. Nenhum input/capture sem consentimento visível.
   Reutilizar pares/rotas previamente autorizados; não abrir firewall
   ou expor pins/segredos. WAN e NICs independentes somente com
   endpoints e autorização confirmados. Android indisponível.
7. Paralelizar tarefas independentes em worktrees e computadores
   reais; agentes autônomos quando disponíveis, revisão central e
   testes cruzados. Não declarar agentes inexistentes. Não medir
   benchmarks de desempenho concorrentes na mesma máquina.
8. Preservar inglês no código, UTF-8, módulos preferencialmente
   abaixo de 800 linhas, zero warnings/erros/supressões, sem hardcode,
   mocks substituindo implementação, dependências sem justificativa
   ou alteração de Cargo.lock não autorizada. Revisar diff/blobs.

## Gates e ambientes

Rust 1.96.0, cargo fmt --all -- --check; cargo clippy --locked -p
intralink-transport --features lan-fixture --all-targets -- -D warnings;
cargo test --locked -p intralink-transport --features lan-fixture;
cargo build --locked --release -p intralink-transport --features
lan-fixture --example striped_media_acceptance.
Preservar 21 modos e testes prévios; acrescentar negativos reais.
Produto Windows: wgc-preview,jpeg-parallel,resource-monitor,input-preview.
Produto Linux: desktop-preview,jpeg-parallel,resource-monitor,input-x11-preview.
Para ambos: clippy --locked -p intralink --features <features>
--all-targets -- -D warnings, test e build --locked --release com as
features correspondentes. Executar gates específicos para qualquer nova
feature. Não mudar ambiente de sistema sem autorização.
Windows target D:\IntraLink-validation-v020\target.
Linux checkout ~/IntraLink-guided-pairing-qualification-20261129,
cargo +1.96.0; source ~/IntraLink-qualification-sysroot-20261128/env.sh
ANTES de export CARGO_TARGET_DIR=$HOME/IntraLink-qualification-pinned-target.
Confirmar arquivos e toolchain; não destruir checkout nem instalar pacotes.
Candidatos únicos e hashes; anteriores preservados. O terceiro Windows
não tinha checkout permanente D:\IntraLink nesta verificação.

## Entrega

Implemente e teste de verdade. Atualize documentação, segurança,
telemetria, changelog, handoff, benchmark com dados brutos, escopos,
falhas, PIDs e hashes. Não misture benchmark de fixture e FPS. Faça
commits pequenos somente validados; confirme branch e remoto, push
normal sem força, verifique HEAD/CI e árvore limpa. Não assuma CI verde.
Ao concluir outro ciclo, gere novo super prompt com SHA, resultados
e bloqueios verificáveis, indicando precisamente o que ainda falta.

IntraLink — One workspace. Your devices. Direct, authenticated connections.
