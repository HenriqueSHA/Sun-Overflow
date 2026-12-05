# 04 — Architecture: on-chain registry of measurements

> Status: validated by the team on 2026-12-04. Scope: hackathon demo (phase 1).
> Portuguese version: [`docs/pt-BR/04-architecture.md`](../pt-BR/04-architecture.md)

## Summary
The ESP32 reads the PZEM-004T and publishes readings as JSON over MQTT. The backend stores each reading with its hash, closes periodic batches into a Merkle tree and writes only each batch's **Merkle root** to a **Rust/Anchor program (smart contract) on Solana**, running on a **local node** (`solana-test-validator`) on the team's laptop. The city hall dashboard shows energy, tCO₂e and batches, and anyone can verify that a reading belongs to a batch anchored on-chain.

Change from the original vision: **anchoring the Merkle root on-chain is now part of the demo**. Credit tokens (SPL Token-2022), marketplace and batteries remain in phase 2.

## Full business flow (defined by the team on 2026-12-04)

```mermaid
flowchart LR
  A[Measure<br/>IoT at the plant] --> B[Detect<br/>surplus]
  B --> C[Register on-chain<br/>batches + Merkle root]
  C --> D[Validate carbon credits<br/>kWh × SIN combined margin = tCO2e]
  C --> E[Redirect the surplus<br/>to the government battery bank]
  E --> F[Public services<br/>lighting, traffic lights, buildings]
  D --> G[Trade<br/>energy and carbon credits]
  F --> G
```

1. **Register on-chain**: reading batches are stored and verifiable (detailed below).
2. **In parallel**, starting from the registered batch:
   - **Validate carbon credits**: the clean energy proven in the batch becomes avoided tCO₂e.
   - **Redirect the energy**: the surplus goes to the government battery bank, which supplies public services.
3. **Trade**: once credits are validated, energy and carbon credits can be sold.

This document details the technical side of step 1. Steps 2 and 3 depend on it, because every credit and every unit of energy traded points back to a registered batch.

## Component diagram

```mermaid
flowchart LR
  subgraph Field["Home / community plant"]
    PZEM[PZEM-004T<br/>V, A, W, kWh, Hz, PF] -->|UART| ESP[ESP32<br/>esp32-pzem004t-01]
  end

  ESP -->|"MQTT · JSON<br/>Wi-Fi · NTP"| BROKER[(Mosquitto broker (Docker)<br/>demo laptop :1883)]

  subgraph Backend["Backend (team laptop)"]
    BROKER --> ING[Ingestor<br/>validates + stores raw payload<br/>+ SHA-256 hash]
    ING --> DB[(Database<br/>readings, batches, proofs)]
    DB --> BAT[Batcher<br/>closes a batch every N min<br/>Merkle tree of readings]
    BAT --> SIGN[Backend keypair<br/>signs the transaction]
  end

  SIGN -->|"anchor_batch(root, device, period, mWh)"| SC[[Anchor program<br/>energy_registry<br/>local Solana node]]
  SC -->|BatchAnchored event + tx signature| DB

  DB --> API[REST API]
  API --> DASH[City hall dashboard<br/>kWh · tCO2e · batches<br/>explorer link · verify reading]
  DASH -.->|reads on-chain root| SC
```

## Device payload (real, current version of 2026-12-04)

```json
// event on broker connection
{"device_id":"esp32-pzem004t-01","timestamp":"2026-12-04T23:18:59-03:00","event":"connected"}

// telemetry, every ~2 s
{
  "device_id": "esp32-pzem004t-01",
  "timestamp": "2026-12-04T23:19:01-03:00",
  "event": "telemetry",
  "voltage_v": 127.6,
  "current_a": 0.262,
  "power_w": 30.7,
  "energy_kwh": 0.008,
  "frequency_hz": 60.0,
  "pf": 0.92
}
```

- MQTT topic: `pzem/dados` (the `device_id` is in the body).
- `event`: `connected` marks the device as online (not batched); only `telemetry` goes into the Merkle tree.
- Constant stream: one reading every ~2 s, about 30 per minute per device.
- `energy_kwh` is **cumulative** on the PZEM: a period's energy is the difference between its last and first readings.
- Time comes from NTP, configured on the ESP32.

## How it works

```mermaid
sequenceDiagram
  participant E as ESP32 + PZEM
  participant M as MQTT broker
  participant B as Backend
  participant C as energy_registry (local Solana node)
  participant P as Dashboard

  E->>M: publishes reading (JSON)
  M->>B: delivers reading
  B->>B: validates, stores raw bytes + SHA-256
  loop every N minutes
    B->>B: builds batch Merkle tree, computes energy_mwh
    B->>C: anchor_batch(device_id, root, start_ts, end_ts, energy_mwh, count)
    C-->>B: BatchAnchored event + tx signature
  end
  P->>B: requests batches, totals and a reading proof
  B-->>P: data + Merkle proof
  P->>C: reads the batch account (PDA)
  P->>P: checks the proof against the on-chain root
```

1. **Measure**: the ESP32 publishes the reading to the broker.
2. **Ingest**: the backend splits by `event` (`connected` updates device status; `telemetry` continues), validates schema and ranges (voltage, frequency, plausible timestamp) and stores **the exact bytes received** with their `SHA-256`. Hashing the raw payload avoids serialization mismatches when re-verifying.
3. **Close the batch**: every N minutes (1 to 2 min in the demo), the backend builds the Merkle tree of the period's readings and computes `energy_mwh` (in **mWh**, integrating `power_w` over time, with the PZEM `energy_kwh` counter as a cross-check), `reading_count`, `start_ts` and `end_ts`.
4. **Anchor**: the backend calls the program's `anchor_batch` instruction. Only the summary goes on-chain; values as integers (mWh).
5. **Convert**: carbon credits are **simulated** in the demo (`tCO₂e = MWh × SIN combined margin factor for the batch month`), computed off-chain and shown on the dashboard (phase 2: mint an SPL token per batch and burn on retirement).
6. **Audit**: on the dashboard, pick a reading; the backend generates the Merkle proof and the front end checks it against the root stored in the batch account on Solana.

## Solana program `energy_registry` (Rust + Anchor, minimal)

On Solana, state lives in **accounts**. We use PDAs (program-derived addresses) so every device and batch has a predictable address.

| Account (PDA) | Seeds | Fields |
|---|---|---|
| `Registry` | `["registry"]` | `authority` (owner), `attestors: Vec<Pubkey>` (up to 5) |
| `Device` | `["device", device_id]` | `registry`, `device_id: String` (≤ 32 bytes), `last_end_ts: i64`, `batch_count: u64`, `total_mwh: u64`, `total_readings: u64` |
| `Batch` | `["batch", device, batch_count (u64 LE)]` | `device`, `index: u64`, `merkle_root: [u8; 32]`, `start_ts`, `end_ts`, `energy_mwh: u64`, `reading_count: u32`, `attestor`, `anchored_at` |

| Instruction / event | Caller | What it does |
|---|---|---|
| `initialize()` | owner | Creates the `Registry` |
| `set_attestor(pubkey, allowed)` | owner | Authorizes the backend keypair to anchor batches |
| `register_device(device_id)` | owner | Creates the authorized sensor account |
| `anchor_batch(merkle_root, start_ts, end_ts, energy_mwh, reading_count)` | attestor | Creates the batch account; requires an authorized attestor, `end_ts > start_ts`, at least one reading, a non-zero root and `end_ts` at most 5 min in the future; rejects a period starting before the device's `last_end_ts` (prevents double counting) and updates totals |
| `event BatchAnchored { device, batch, index, merkle_root, start_ts, end_ts, energy_mwh, reading_count }` | — | Feeds the dashboard; the transaction shows on Solana Explorer (devnet) |

Cost: free on devnet (faucet SOL). On mainnet each transaction costs ~0.000005 SOL in fees and each batch account locks ~0.002 SOL of rent (refunded if the account is closed). At scale we can keep only the event or close old accounts.

## Stack (decided on 2026-12-04, see ADR-0001)

| Part | Choice | Why |
|---|---|---|
| On-chain program | Rust + **Anchor** | Solana's standard framework: accounts, validation and generated IDL |
| Network | **Local Solana node** (`solana-test-validator`) | Same Solana runtime, no faucet or internet needed. Devnet was dropped on 2026-12-05: the faucet blocked the airdrop (per-IP rate limit) and the deploy needs ~4 SOL. The code already accepts `CLUSTER=devnet` if that changes |
| Hash and Merkle | SHA-256 + `rs_merkle` | SHA-256 is native on Solana and in Rust |
| Backend | Rust: `rumqttc` (MQTT) + `rs_merkle` + `anchor-client` + `rusqlite` | One language from broker to blockchain, reuses the program types |
| Broker | Mosquitto on the laptop | Already used by the ESP32 |
| Database | SQLite (demo) | Zero setup |
| Dashboard | To be decided (web app reading the API and the batch account with `@solana/web3.js`) | The TypeScript client comes from the Anchor IDL |
| Tokens (phase 2) | SPL Token-2022 with metadata | Mint per batch, burn on credit retirement |

## Decisions made
- Only the Merkle root per batch goes on-chain, never individual readings.
- In the demo, the backend keypair attests the data; the ESP32 does not sign readings yet. Next step: the ESP32 signs with **Ed25519**, the same algorithm as Solana keys, verified through Solana's native Ed25519 program.
- Carbon credits are **simulated** in the demo: a dashboard calculation, with no certification or token (tokenization in phase 2). The on-chain registry of measurements is real.

## Avoided CO₂ calculation (decided on 2026-12-05)

Carbon credits are simulated in the demo, but the calculation follows the methodology used for renewable energy projects (CDM): the Brazilian grid (SIN) **combined margin** factor published by MCTI.

```
EF_CM (tCO₂/MWh) = 0.75 × EF_OM (operating margin, monthly) + 0.25 × EF_BM (build margin, yearly)
avoided tCO₂e    = batch energy (MWh) × EF_CM for the batch month
```

- **Why combined margin**: a credit measures what solar generation **avoided**. The plants displaced at the margin are thermal plants, not the grid average. The 75/25 weights are the CDM ones for solar and wind.
- **Average (inventory) factor**: used only for a different metric, the city hall's own consumption (scope 2), if the dashboard shows it. In 2025 it was about 0.02 to 0.03 tCO₂/MWh.
- **Right month**: each batch uses the factor for its `start_ts` month. A month not yet published uses the latest available one and is flagged as "provisional".
- **Audit**: the batch stores in the database the factor used, its reference month and its source, so the number can be recomputed later.
- **Values**: taken from the official MCTI spreadsheets (gov.br/mcti, SIN emission factors) and kept in `onchain/backend/emission_factors.csv` (`month,om_tco2_mwh,bm_tco2_mwh,status,source`, with `status` = `official` or `placeholder`). Today there is only one **placeholder** row (0.04, the old value); the 2026 values still need to be loaded.
- **Updating**: edit the CSV and restart the backend. On startup it reloads the `emission_factors` table and recomputes batches with no factor or a provisional one; batches with an official factor stay as they are.

## Implementation (`onchain/` folder, 2026-12-05)

Anchor 0.32.1 workspace with the program in `onchain/programs/energy_registry/src/lib.rs` and Rust integration tests (`anchor-client`) in `onchain/tests/src/registry_flow.rs`.

- Program ID (localnet): `2scb9PfK91g33FRQEBg4MFJUzkpKmTijdKegf3m9vzmb`. The program keypair lives in `onchain/target/deploy/` (not in Git); for the whole team to use the same ID, share that file outside the repository, or run `anchor keys sync` to generate your own.
- The test covers: `initialize`, `set_attestor`, `register_device`, two consecutive batches, and rejection of an overlapping period, empty period, batch without readings, zero root, unauthorized signer and revoked attestor.

Run (needs Rust, Solana CLI 3.x and Anchor 0.32):

```bash
cd onchain
anchor build
anchor test            # starts a temporary solana-test-validator, deploys and runs the tests
```

Persistent local node (for the backend to develop against):

```bash
solana-test-validator -r          # in a separate terminal; -r resets the ledger
cd onchain && anchor deploy       # cluster = localnet in Anchor.toml
```

For devnet: `solana config set -u devnet`, `solana airdrop 2`, and set `cluster = "devnet"` in `Anchor.toml` (a `[programs.devnet]` section with the same ID).

### Admin CLI (`registry-admin`)

Sets up and inspects the program without hand-written transactions. Every command is idempotent (safe to rerun).

```bash
cd onchain
cargo run -p registry-admin -- setup        # creates the registry, generates and funds the backend keypair, authorizes it and registers esp32-pzem004t-01
cargo run -p registry-admin -- status       # registry, attestors, device totals and latest batches
cargo run -p registry-admin -- demo-batch --energy-mwh 500   # anchors a fake batch (test the dashboard without the meter)
```

- The backend keypair lives at `~/.config/sun-overflow/backend.json` (outside the repository); the backend uses that file to sign `anchor_batch`.
- Other commands: `init`, `set-attestor <pubkey> [--revoke]`, `register-device <id>`. Global options: `-u localnet|devnet|<url>` and `--wallet`.

### Backend (`sun-backend`, `onchain/backend/`)

One Rust binary covers the whole path: broker → database → Merkle → Solana → API. Tested end to end on 2026-12-05 with the simulator, the team broker (172.20.10.3) and the local validator: batches anchored and a Merkle proof checked against the root read from the on-chain account.

| Part | File | What it does |
|---|---|---|
| Ingestor | `src/ingest.rs` | Subscribes to `pzem/dados` (`rumqttc`), validates `device_id` (1 to 32 bytes) and ranges (voltage, current, power, frequency, PF), stores the **exact bytes** and their `SHA-256` in SQLite. `connected` becomes an event; `telemetry` and `energy_reset` go into batches; out-of-range readings are `rejected` with a reason. If the `timestamp` is `unsynced` or more than 5 min away from the server clock, the receive time is used (`ts_source = server`). Re-subscribes on every reconnect. |
| Batcher + Solana | `src/chain.rs` | Every `BATCH_SECS` (default 60 s), per device: builds the Merkle tree (`rs_merkle`, SHA-256) of pending readings, integrates `power_w` over time (trapezoid, gaps capped at 10 s) into `energy_mwh`, keeps the PZEM counter as a cross-check (skipping the negative jump of a reset) and calls `anchor_batch`. Readings are marked `batched` only after the transaction confirms; on failure the next round retries. A device not registered on-chain logs a warning with the command to register it. Runs on its own thread because the blocking `anchor-client` owns a Tokio runtime. |
| API | `src/api.rs` | `axum` on port **8787** (permissive CORS; serves `backend/static/` at `/` once the dashboard exists). |
| Simulator | `src/bin/simulator.rs` | Publishes JSON identical to the firmware's (default `esp32-sim-01`, every 2 s). Demo fallback without the meter. |

Endpoints:

| Route | Returns |
|---|---|
| `GET /api/summary` | Batches, anchored and pending readings, energy (mWh/kWh), avoided tCO₂e and kgCO₂e (summed batch by batch, each with its own month's combined-margin factor), latest loaded factor, number of batches with a provisional factor, cluster and program ID. Each batch in `/api/batches` includes `emission_factor` (month, value, provisional, source) and `avoided_kgco2e` |
| `GET /api/devices` | Each device with its last reading, `online` (published in the last 15 s) and anchored totals |
| `GET /api/readings?device=&limit=` | Latest readings (default 60), with raw payload and hash |
| `GET /api/batches?device=&limit=` | Batches with root, PDA, signature and Solana Explorer link |
| `GET /api/batches/{id}` | Batch + readings in leaf order |
| `GET /api/readings/{id}/proof` | Merkle proof (hashes, bytes, index, leaf count) checked against the database root |
| `GET /api/readings/{id}/verify` | Full audit: reads the root from the on-chain `Batch` account and checks the proof against it (`verified: true`) |

Running the demo (one terminal per command, from `onchain/`):

```bash
solana-test-validator -r
anchor deploy && cargo run -p registry-admin -- setup
cargo run -p sun-backend
```

- Simulator (optional): `cargo run -p registry-admin -- register-device esp32-sim-01` once, then `cargo run -p sun-backend --bin simulator`.
- Configuration via environment variable or flag: `MQTT_HOST` (default `127.0.0.1`), `MQTT_PORT`, `MQTT_TOPIC`, `DB_PATH` (default `data/sun.db`, ignored by Git), `CLUSTER` (`localnet`/`devnet`/URL), `BACKEND_KEY`, `BATCH_SECS`, `EMISSION_FACTORS_CSV` (default `backend/emission_factors.csv`), `API_ADDR`, `STATIC_DIR`.
- `-r` on the validator wipes the ledger: after it, run `anchor deploy` and `setup` again and delete `data/sun.db` (its batches would no longer exist on-chain).
- Known limitation: the energy between the last reading of one batch and the first of the next (~2 s) is not in any batch.

### Local broker (Mosquitto in Docker, 2026-12-05)

To cut the number of laptops at the presentation, the broker runs on the same laptop as the backend and the local node.

- Start: `docker compose -f infra/mosquitto/docker-compose.yml up -d` (restarts with Docker). Config in `infra/mosquitto/mosquitto.conf`: `listener 1883 0.0.0.0` and `allow_anonymous true` (demo LAN only).
- Address for the ESP: **the laptop's IP on the hotspot (172.20.10.2 today), port 1883**. The iPhone hotspot may change the IP; check with `ip -4 addr show wlp0s20f3` before flashing the ESP.
- Firmware: `MQTT_BROKER = "172.20.10.2"` (ESP flashed on 2026-12-05). During the switch a temporary bridge pulled `pzem/dados` from the old broker (172.20.10.3); it has been removed. If the IP changes, the same trick works with a `connection` + `topic pzem/dados in 0` block in `mosquitto.conf`.
- The backend, the simulator and `mqtt-tap` default to `127.0.0.1:1883`. `mqtt-tap` prints the raw topic traffic, without going through the backend.
- Broker logs: `docker logs -f sun-mosquitto` (shows every client that connects, including the ESP).

### Dashboard (`onchain/backend/static/index.html`, 2026-12-05)

A single HTML + plain JavaScript page served by the backend at **http://localhost:8787/** (no build, no dependencies; only the fonts come from Google Fonts, with local fallbacks). Refreshes every 2 s from the API.

- **Animated flow**: IoT meter → MQTT broker → Backend (SHA-256) → Merkle batch → On-chain record. A yellow pulse runs through it on each reading and a green one on each anchored batch.
- **Indicators**: live power (V, A, PF, Hz), energy proven on-chain (Wh), avoided CO₂ (g, flagged as provisional until the MCTI factor is loaded) and auditable readings.
- **Chart** of the last 5 minutes of power, with green lines at batch boundaries; countdown to the next batch; meter status (online when it published in the last 15 s).
- **Audit**: on each batch, "Verify" picks a random reading and shows the raw JSON, its hash, the Merkle path and the root stored in the batch account on Solana. **The browser recomputes** the SHA-256 and the root itself (Web Crypto, same algorithm as `rs_merkle`) and compares it with the on-chain root. "Simulate tampering" raises the reading's power by 50% and shows the proof failing.

## Open questions
1. ~~Dashboard~~ **Resolved (2026-12-05)**: plain HTML + JavaScript served by the backend (see "Dashboard").
2. ~~Batch interval for the demo~~ **Resolved (2026-12-05)**: 60 s by default (`BATCH_SECS`).
3. ~~Energy resolution~~ **Resolved (2026-12-05)**: the program stores energy in **mWh** (`energy_mwh: u64`), so short batches don't round to zero. The backend integrates `power_w` over time and uses the PZEM `energy_kwh` counter (1 Wh steps) as a cross-check.
4. Load the 2026 operating margin (monthly) and build margin (yearly) factors from the MCTI spreadsheets.
5. Surplus: one PZEM measures a single circuit. Decide whether this sensor is on generation or load, and whether the other side will be a second PZEM or a simulated value.
