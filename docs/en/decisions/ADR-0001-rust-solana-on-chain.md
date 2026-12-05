# ADR-0001 — Rust and Solana for the program and the on-chain part

- Status: accepted
- Date: 2026-12-04
- Portuguese version: [`docs/pt-BR/decisions/ADR-0001-rust-solana-on-chain.md`](../../pt-BR/decisions/ADR-0001-rust-solana-on-chain.md)

## Context
The demo anchors on-chain the Merkle root of each batch of sensor readings. The initial proposal used Solidity on an EVM testnet (Polygon Amoy or Base Sepolia).

## Options
1. Solidity + EVM (Polygon Amoy / Base Sepolia).
2. **Rust + Anchor on Solana (devnet).**

## Decision
Option 2, chosen by the team: the program (smart contract) and the whole on-chain part are written in **Rust with Anchor**, on **Solana devnet**. The backend is also in Rust (`rumqttc`, `rs_merkle`, `anchor-client`) to reuse the program types.

## Consequences
- State lives in accounts (PDAs `Registry`, `Device`, `Batch`) instead of mappings; each batch takes an account with rent.
- SHA-256 hashing (native on Solana) instead of keccak256.
- Very low fees and fast confirmation, good for many batches.
- Ed25519 signing on the ESP32 becomes natural later (same algorithm as Solana keys).
- Phase 2: credits as SPL Token-2022 (mint per batch, burn on retirement) instead of ERC-1155.
- Steeper learning curve than Solidity; Rust, Solana CLI and Anchor must be installed on the team's machines.

## Update (2026-12-05)

The demo runs on a **local Solana node** (`solana-test-validator`), not devnet. The devnet faucet blocked the airdrop (per-IP rate limit) and deploying the program (261 KB) needs ~4 SOL. The program, accounts and transactions are the same; the backend and `registry-admin` accept `-u devnet` / `CLUSTER=devnet` if the team gets SOL later.
