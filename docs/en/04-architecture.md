# 04 — Architecture: on-chain registry of measurements

> Status: validated by the team on 2026-12-04. Scope: hackathon demo (phase 1).
> Portuguese version: [`docs/pt-BR/04-architecture.md`](../pt-BR/04-architecture.md)

## Summary
The ESP32 reads the PZEM-004T and publishes readings as JSON over MQTT. The backend stores each reading with its hash, closes periodic batches into a Merkle tree and writes only each batch's **Merkle root** to a **Rust/Anchor program (smart contract) on Solana devnet**. The city hall dashboard shows energy, tCO₂e and batches, and anyone can verify that a reading belongs to a batch anchored on-chain.

Change from the original vision: **anchoring the Merkle root on-chain is now part of the demo**. Credit tokens (SPL Token-2022), marketplace and batteries remain in phase 2.

## Full business flow (defined by the team on 2026-12-04)

```mermaid
flowchart LR
  A[Measure<br/>IoT at the plant] --> B[Detect<br/>surplus]
  B --> C[Register on-chain<br/>batches + Merkle root]
  C --> D[Validate carbon credits<br/>kWh × SIN factor = tCO2e]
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

  ESP -->|"MQTT · JSON<br/>Wi-Fi · NTP"| BROKER[(Mosquitto broker<br/>172.20.10.3:1883)]

  subgraph Backend["Backend (team laptop)"]
    BROKER --> ING[Ingestor<br/>validates + stores raw payload<br/>+ SHA-256 hash]
    ING --> DB[(Database<br/>readings, batches, proofs)]
    DB --> BAT[Batcher<br/>closes a batch every N min<br/>Merkle tree of readings]
    BAT --> SIGN[Backend keypair<br/>signs the transaction]
  end

  SIGN -->|"anchor_batch(root, device, period, Wh)"| SC[[Anchor program<br/>energy_registry<br/>Solana devnet]]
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
  participant C as energy_registry (Solana devnet)
  participant P as Dashboard

  E->>M: publishes reading (JSON)
  M->>B: delivers reading
  B->>B: validates, stores raw bytes + SHA-256
  loop every N minutes
    B->>B: builds batch Merkle tree, computes energyWh
    B->>C: anchor_batch(device_id, root, start_ts, end_ts, energy_wh, count)
    C-->>B: BatchAnchored event + tx signature
  end
  P->>B: requests batches, totals and a reading proof
  B-->>P: data + Merkle proof
  P->>C: reads the batch account (PDA)
  P->>P: checks the proof against the on-chain root
```

1. **Measure**: the ESP32 publishes the reading to the broker.
2. **Ingest**: the backend splits by `event` (`connected` updates device status; `telemetry` continues), validates schema and ranges (voltage, frequency, plausible timestamp) and stores **the exact bytes received** with their `SHA-256`. Hashing the raw payload avoids serialization mismatches when re-verifying.
3. **Close the batch**: every N minutes (1 to 2 min in the demo), the backend builds the Merkle tree of the period's readings and computes `energyWh = (last energy_kwh − first energy_kwh) × 1000`, `readingCount`, `startTs` and `endTs`.
4. **Anchor**: the backend calls the program's `anchor_batch` instruction. Only the summary goes on-chain; values as integers (Wh).
5. **Convert**: carbon credits are **simulated** in the demo (`tCO₂e = MWh × Brazilian grid (SIN) emission factor`), computed off-chain and shown on the dashboard (phase 2: mint an SPL token per batch and burn on retirement).
6. **Audit**: on the dashboard, pick a reading; the backend generates the Merkle proof and the front end checks it against the root stored in the batch account on Solana.

## Solana program `energy_registry` (Rust + Anchor, minimal)

On Solana, state lives in **accounts**. We use PDAs (program-derived addresses) so every device and batch has a predictable address.

| Account (PDA) | Seeds | Fields |
|---|---|---|
| `Registry` | `["registry"]` | `authority` (owner), `attestors: Vec<Pubkey>` (up to 5) |
| `Device` | `["device", device_id]` | `device_id: [u8; 32]`, `last_end_ts: i64`, `batch_count: u64`, `total_wh: u64` |
| `Batch` | `["batch", device, batch_count]` | `merkle_root: [u8; 32]`, `start_ts`, `end_ts`, `energy_wh: u64`, `reading_count: u32` |

| Instruction / event | Caller | What it does |
|---|---|---|
| `initialize()` | owner | Creates the `Registry` |
| `set_attestor(pubkey, allowed)` | owner | Authorizes the backend keypair to anchor batches |
| `register_device(device_id)` | owner | Creates the authorized sensor account |
| `anchor_batch(merkle_root, start_ts, end_ts, energy_wh, reading_count)` | attestor | Creates the batch account; rejects a period starting before the device's `last_end_ts` (prevents double counting) and updates totals |
| `event BatchAnchored { device, batch, merkle_root, start_ts, end_ts, energy_wh }` | — | Feeds the dashboard; the transaction shows on Solana Explorer (devnet) |

Cost: free on devnet (faucet SOL). On mainnet each transaction costs ~0.000005 SOL in fees and each batch account locks ~0.002 SOL of rent (refunded if the account is closed). At scale we can keep only the event or close old accounts.

## Stack (decided on 2026-12-04, see ADR-0001)

| Part | Choice | Why |
|---|---|---|
| On-chain program | Rust + **Anchor** | Solana's standard framework: accounts, validation and generated IDL |
| Network | **Solana devnet** | Free (`solana airdrop`), ~0.4 s confirmation, good explorer |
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

## Open questions
1. Dashboard: front-end technology (TypeScript web app or Rust/WASM).
2. Batch interval for the demo.
3. Energy resolution: the PZEM `energy_kwh` counter steps by 1 Wh. At ~30 W, a 1 to 2 min batch holds 0 or 1 Wh. Options: 5 min batches, or store mWh by integrating `power_w` over time (with the PZEM counter as a cross-check).
4. Surplus: one PZEM measures a single circuit. Decide whether this sensor is on generation or load, and whether the other side will be a second PZEM or a simulated value.
