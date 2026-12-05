# Changelog

All notable changes to this project are documented here.
Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), versioning: [SemVer](https://semver.org/).

## [Unreleased]

### Changed
- The demo runs on a local Solana node (`solana-test-validator`) instead of devnet.

### Added
- City hall dashboard at `http://localhost:8787/`: animated data flow, live power, on-chain energy and CO₂, batch list, and in-browser Merkle proof verification with a tampering demo.
- Local Mosquitto broker in Docker (`infra/mosquitto/`), and `mqtt-tap` to watch raw MQTT traffic.
- Live readings and batches monitor (`onchain/scripts/watch-readings.py`).
- Backend `sun-backend` (`onchain/backend`): MQTT ingestor for `pzem/dados`, SQLite storage of raw payloads and SHA-256 leaves, Merkle batches anchored with `anchor_batch`, and REST API with on-chain proof verification.
- Avoided CO₂ uses the MCTI combined-margin factor (0.75 operating + 0.25 build margin) of each batch's month, loaded from `onchain/backend/emission_factors.csv`; each batch stores the factor it used and provisional factors are recomputed on restart. Replaces the fixed `EMISSION_FACTOR`.
- Meter simulator (`sun-backend --bin simulator`) publishing firmware-shaped readings.
- Solana program `energy_registry` (Rust/Anchor) in `onchain/`: registry, attestors, devices and Merkle-root batches in mWh, with integration tests on a local validator.
- Admin CLI `registry-admin` (`onchain/cli`): setup, status, attestors, devices and demo batches.
- Engineering standards (Git, versioning, code quality, infrastructure, engineering) in `docs/*/engineering-standards.md`.
- Project name: Sun Overflow.
- Project vision and brainstorm (`docs/pt-BR/`).
- Idea one-pager (`docs/artifacts/ideia-one-pager.html`).
- Git workflow guide (`CONTRIBUTING.md`, `CONTRIBUTING.pt-BR.md`), issue and PR templates.
- Detailed issue, branch and commit rules and a Research issue template.
- Zero-carbon city proposal (community solar for buses, schools, public offices and health centers) and phased roadmap (blockchain in phase 2).
