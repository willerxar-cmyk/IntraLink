# MISSÃO — INTRALINK: LATÊNCIA INTERATIVA E TRANSPORTE REAL

Continue efetivamente no repositório permanente D:\IntraLink, branch main.
Leia integralmente docs/HANDOFF.md, docs/PARALLEL-MEDIA.md, docs/SECURITY.md,
docs/TELEMETRY.md, docs/BUILD-VALIDATION.md, docs/WORKSPACE.md e
benchmarks/desktop-bound-local-policy-20261129.txt.
Revisão funcional validada: f8196ca322d2188cb33f56a0fbff5745e5982575.
Antes de modificar, confirme HEAD, origin/main, CI, estado de worktrees,
processos e artefatos. Não reinicie nem sobrescreva candidatos existentes.
Use o máximo de subagentes reais independentes quando disponíveis;
caso indisponíveis, paralelize trabalho efetivo por dispositivo sem
inventar agentes. Preserve aprovação local, identidade, grants e fail-closed.

## Estado comprovado
- Rust 1.96.0: Windows e Linux, 148 core e 154 transport por OS;
  app Windows 195, Linux 176: 975 testes regulares executados.
- v14 opt-in: --media-window 1..8 no CLIENT Windows/Linux; limite local
  tipado, não serializado. Protocolo mantém oito créditos wire; default
  oito. --precise-pacing no CLIENT Windows com WGC e --parallel-media.
  Worker usa temporizador nativo existente, cancelamento e join, sem
  alteração de resolução global. v13 e padrões existentes preservados.
- Esperas independentes no segundo Windows: Tokio p50 31,048 ms, nativo
  17,104 ms; 720 amostras. Não confundir esperas/s com FPS de KVM.
- 42 cenários reais de JPEG pré-codificado, loopback, 7.560 quadros
  validados, qualidade 75, 1080p, ceiling 60. Mesma carga dentro de cada
  plataforma, três repetições por configuração, ACK pós-decode igual
  para v13/v14 nesse benchmark; não equivale ao ACK v13 de produção.
- Windows visual v14: 33,180 FPS Tokio8 -> 58,383 precise8;
  precise2 58,336 FPS. Denso precise8 55,960 FPS p95 116,606 ms ->
  precise2 57,931 FPS p95 35,130 ms; p99 128,249 -> 38,936 ms.
- Linux denso Tokio8 36,488 FPS p95 173,525 ms -> Tokio2
  36,139 FPS p95 68,476 ms; p99 213,422 -> 81,820 ms.
  Decode denso ~26,3 ms permanece gargalo. Sem prova de 60 FPS
  sustentados, apresentação física, superioridade v14 geral ou LAN
  neste ciclo. Manter escolhas explícitas; não trocar padrões.
- Testes nativos: cancelamento/join e duas ordens de stop no Windows
  preciso cap2; Linux Xvfb JPEG cap2 com input/3 independente.
- Candidatos preservados em dist/bound-local-policy-qualification-20261129
  no Windows e ~/IntraLink-candidates/bound-local-policy-qualification-20261129
  no Linux; consulte evidências e hashes no relatório.

## Próxima missão
1. Confirme a CI da revisão publicada; preserve a prova do código, lockfile,
   candidatos e resultados. Use worktrees isoladas Linux e target dedicado.
2. Execute benchmark bilateral real de JPEG em LAN autorizada com os pares
   existentes, identidade e perfil explícitos. Compare v13/v14, cap 1/2/4/8,
   pacing padrão/preciso e RTT/backlog; medir throughput, p50/p95/p99,
   FPS por segundo, perdas, CPU e RSS. Não automatizar aprovação,
   criar grants, capturar desktop pessoal ou injetar input sem autorização.
3. Otimize decode denso e transferência de superfícies, depois capture +
   encode + transport + decode + apresentação native. Repetir qualificação
   WGC gerada com 1200 registros e inspeção dos piores segundos; medir
   RX/DEC/VIEW, fidelidade, CPU/GPU/RSS. Não inferir 60 FPS sustentados
   apenas de JPEG pré-codificado. Considerar pacing preciso opt-in
   também para v13 somente após análise de compatibilidade.
4. Avalie política adaptativa de créditos com histerese e sinais reais
   de RTT/decode/throughput; cap baixo intencional não é congestão.
   Preserve limites absolutos, ACK ordenado, drain, deadlines e cancelamento.
5. Projetar e implementar recuperação/resync v15 versionada, com
   epoch/keyframe, créditos globais, FIN, rejeição de replay,
   reparação seletiva limitada e sem fallback silencioso. Não alterar
   ALPNs v13/v14 nem remover a confirmação autenticada para ganhar RTT.
6. Progredir KVM físico autorizado, espacial até 8 dispositivos, WAN
   confiável, codecs e testes reais; Android depende de dispositivo
   disponível. Não apresentar fixtures sintéticas como produção.
7. Executar fmt, Clippy estrito -D warnings, testes core/transport/app,
   builds Release Windows e Linux; CI e hashes. Mantenha cada arquivo
   abaixo de 800 linhas, sem hardcode de dados de produção, documentação
   e testes de falhas. Registre resultados medidos, limites e falhas,
   faça commits pequenos, push sem force e confirme origin/main.
8. Ao encerrar novo ciclo, atualizar HANDOFF e gerar novo super prompt
   autocontido com revisão, comandos, evidências e pendências reais.
