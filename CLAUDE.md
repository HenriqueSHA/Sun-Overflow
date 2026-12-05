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
Rust + Solana (ADR-0001): programa on-chain em Rust/Anchor num **nó Solana local** (`solana-test-validator` neste notebook; devnet descartada em 05/12/2026 por falta de SOL no faucet); backend Rust (rumqttc, rs_merkle, anchor-client, rusqlite); Mosquitto (Docker); SQLite; painel em HTML + JS puro.
- Programa on-chain: `cd onchain && anchor build` / `anchor test` (sobe validador local temporário). Nó local persistente: `solana-test-validator` (sem `-r`, para manter os lotes; `-r` zera o ledger) + `anchor deploy` + `cargo run -p registry-admin -- setup` (depois `status` / `demo-batch`). Energia em mWh.
- Backend: `cargo run -p sun-backend` (MQTT do broker local 127.0.0.1:1883 → SQLite → lotes Merkle on-chain → API em :8787). Simulador: `cargo run -p sun-backend --bin simulator`. Painel: http://localhost:8787/ (`onchain/backend/static/index.html`, HTML + JS puro, sem build).

- Broker: Mosquitto em Docker neste notebook (IP no hotspot 172.20.10.2, porta 1883): `docker compose -f infra/mosquitto/docker-compose.yml up -d`. A ESP publica direto aqui (`MQTT_BROKER = "172.20.10.2"`). Monitor bruto: `cargo run -p sun-backend --bin mqtt-tap`.

## Onde está cada coisa
- Visão e brainstorm: `docs/pt-BR/00-vision.md`, `docs/pt-BR/01-brainstorm.md`
- Referências (fotos do quadro): `docs/references/`
- One-pager: `docs/artifacts/`
- Arquitetura e fluxo on-chain: `docs/pt-BR/04-architecture.md`, `docs/en/04-architecture.md`
- Decisões: `docs/*/decisions/`
