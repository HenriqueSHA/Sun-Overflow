# Sun Overflow

[Português](README.pt-BR.md)

> FACS Hackathon · Unifacs · 2026-12-04 · Theme: **Smart City**

**Make better use of every clean kWh in the city, and prove it with trustworthy data.**
Surplus solar energy from rooftops is measured by IoT sensors, recorded on a blockchain and turned into traceable carbon credits, which the city government uses to prove it produces clean energy. The physical surplus feeds community battery banks that power public infrastructure such as street lighting.

📄 Idea one-pager: [docs/artifacts/ideia-one-pager.html](docs/artifacts/ideia-one-pager.html)

## Pillars
1. **Energy and efficiency** (focus): surplus stored and used by the public grid; low-yield panel detection; peak shaving.
2. **Sustainability**: clean energy becomes carbon credits and renewable energy certificates.
3. **Trustworthy data** (differentiator): measured at the source, recorded on-chain, fully traceable.

## How it works
```
Sun → home panel → IoT sensors (generation and consumption)
  → surplus detected → auditable record (on-chain in phase 2)
  → carbon credit (tCO₂e) → city government and marketplace
  → surplus energy → battery bank → street lighting
```

## Today's deliverables
- POC/demo: real IoT → surplus detection → auditable record → city dashboard (buildings and electric bus fleet covered by clean energy) with credits. Blockchain, marketplace and batteries come in phase 2.
- Sales pitch: slides, animations, narration and prototype videos.

## Documentation
| File | Content |
|---|---|
| `docs/pt-BR/` and `docs/en/` | Vision, brainstorm, plan, architecture (same file names in both) |
| [docs/references/](docs/references/) | Whiteboard photos and raw material |
| [CONTRIBUTING.md](CONTRIBUTING.md) | **Git workflow** (required reading) |
| [docs/en/engineering-standards.md](docs/en/engineering-standards.md) | **Standards** for Git, versioning, code quality, infrastructure and engineering (required reading) |
| [docs/en/04-architecture.md](docs/en/04-architecture.md) | Architecture and on-chain flow |
| [CHANGELOG.md](CHANGELOG.md) | Version history |

## Stack
**Rust + Solana**: ESP32 + PZEM-004T publishing over MQTT (Mosquitto), Rust backend and a Rust/Anchor on-chain program on Solana devnet. See [docs/en/04-architecture.md](docs/en/04-architecture.md) and [ADR-0001](docs/en/decisions/ADR-0001-rust-solana-on-chain.md).
