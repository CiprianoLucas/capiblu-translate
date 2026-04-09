# Capiblu Tradutor

Aplicativo desktop para traducao de conversas em tempo real a partir da tela, ajudando equipes que precisam atender clientes em idiomas diferentes sem sair do fluxo de atendimento.

## Visao geral

- O produto captura uma area da tela onde a conversa acontece.
- O sistema identifica idioma, organiza as mensagens e mostra o chat traduzido.
- A pessoa atendente escreve a resposta em seu idioma e recebe a versao traduzida para enviar ao cliente.
- O objetivo principal e reduzir barreiras de idioma em operacoes de atendimento, vendas e suporte.

## Problema que resolve

- Dificuldade de atender clientes internacionais sem equipe fluente em todos os idiomas.
- Perda de tempo alternando entre plataformas de chat e tradutores externos.
- Risco de erro de contexto ao traduzir mensagens manualmente.

## Como funciona

1. Usuario posiciona a janela de captura sobre o chat.
2. Ao clicar em `Traduzir chat`, o app captura somente a area definida.
3. A IA extrai as mensagens e retorna um chat estruturado.
4. O painel exibe o conteudo traduzido e permite traduzir a resposta do atendente.

## Instalacao no Windows

- O build para Windows ja esta pronto.
- Basta executar `capiblu-tradutor.exe` e seguir a instalacao.
- Ao finalizar, abra a aplicacao e informe um token da OpenAI (ChatGPT).
- O token deve ter permissao de acesso para:
  - `Model capabilities - Chat completions`
  - `Assistants`

## Regras de negocio

- A captura ocorre somente sob acao explicita do usuario (`Traduzir chat`).
- A captura considera apenas a regiao da janela de scanner.
- O sistema preserva a ordem de leitura da conversa (de cima para baixo).
- O idioma da conversa e detectado automaticamente a cada nova captura.
- O idioma escolhido no painel e aplicado de forma global (interface e traducoes).
- O uso da traducao depende de token da OpenAI valido configurado no app.
- O resultado da traducao da resposta sempre inclui traducao de volta para conferencia.

## Avaliacao tecnica

### Stack e arquitetura

- Desktop cross-platform com `Tauri` (backend `Rust`) e frontend `React + TypeScript`.
- Interface com duas janelas: scanner (overlay) e painel de controle.
- Comunicacao backend/frontend por eventos e comandos Tauri.
- Integracao com modelo multimodal da OpenAI para OCR + traducao estruturada.

### Competencias demonstradas no projeto

- Engenharia de produto desktop com foco em UX operacional.
- Integracao de IA em fluxo real de negocio (captura -> extracao -> traducao -> resposta).
- Tratamento de consistencia de dados (ordem de mensagens, idioma detectado, fallbacks).
- Internacionalizacao da interface (multiplos idiomas).
- Organizacao de codigo entre camada de captura, servicos de IA e camada de UI.

## Cenarios de uso

- Atendimento ao cliente em operacoes internacionais.
- Times comerciais com leads em varios paises.
- Suporte tecnico com usuarios de diferentes idiomas.

## Status do projeto

- Projeto funcional em evolucao continua.
- Foco atual em confiabilidade da extracao, qualidade de traducao e experiencia do operador.
