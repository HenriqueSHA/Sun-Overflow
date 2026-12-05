# Sun Overflow — Hackathon FACS/Unifacs

Segue o fluxo padrão da skill `fluxo-de-projeto`, compactado para um hackathon de um dia (04/12/2026). Fase atual: 2 (brainstorm) → definição de stack e escopo da demo.

## Aprovação
- Modo Git: **manual** (projeto em grupo, 3 pessoas). Os humanos rodam os comandos Git; Claude diz quais arquivos adicionar, sugere a mensagem de commit e explica os comandos.
- Documentação bilíngue: `docs/pt-BR/` e `docs/en/`, `README.md` (inglês) e `README.pt-BR.md`.
- Branch, commit, issue e PR em inglês, conforme `CONTRIBUTING.md`.

## Regras específicas deste projeto
- Padrões de Git, versionamento, qualidade, infra e engenharia em `docs/*/engineering-standards.md`: seguir sempre e atualizar (pt e en) a cada mudança de padrão ou configuração do repositório.
- Sempre que a ideia evoluir: atualizar os arquivos de `docs/` e republicar o one-pager (`docs/artifacts/ideia-one-pager.html` → https://claude.ai/artifact/Ai2HGBYvQjk4P9YnfxG2yX).
- Entregas do dia: POC/demo funcionando + pitch (slides, animações, narração, vídeos do protótipo).
- Custos e números de mercado nos docs são estimativas; conferir antes de ir para os slides.

## Stack e comandos
Rust + Solana (ADR-0001): programa on-chain em Rust/Anchor na Solana devnet; backend Rust (rumqttc, rs_merkle, anchor-client, rusqlite); Mosquitto; SQLite. Painel a definir. Comandos de build e teste entram quando o código existir.

## Onde está cada coisa
- Visão e brainstorm: `docs/pt-BR/00-vision.md`, `docs/pt-BR/01-brainstorm.md`
- Referências (fotos do quadro): `docs/references/`
- One-pager: `docs/artifacts/`
- Arquitetura e fluxo on-chain: `docs/pt-BR/04-architecture.md`, `docs/en/04-architecture.md`
- Decisões: `docs/*/decisions/`
