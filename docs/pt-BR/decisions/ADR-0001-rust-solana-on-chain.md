# ADR-0001 — Rust e Solana para o programa e a parte on-chain

- Status: aceita
- Data: 04/12/2026
- Versão em inglês: [`docs/en/decisions/ADR-0001-rust-solana-on-chain.md`](../../en/decisions/ADR-0001-rust-solana-on-chain.md)

## Contexto
A demo grava on-chain o Merkle root de cada lote de leituras do sensor. A proposta inicial usava Solidity numa testnet EVM (Polygon Amoy ou Base Sepolia).

## Opções
1. Solidity + EVM (Polygon Amoy / Base Sepolia).
2. **Rust + Anchor na Solana (devnet).**

## Decisão
Opção 2, por escolha da equipe: o programa (smart contract) e toda a parte on-chain são feitos em **Rust com Anchor**, na **Solana devnet**. O backend também em Rust (`rumqttc`, `rs_merkle`, `anchor-client`), para reaproveitar os tipos do programa.

## Consequências
- Estado em contas (PDAs `Registry`, `Device`, `Batch`) em vez de mappings; cada lote ocupa uma conta com *rent*.
- Hash SHA-256 (nativo na Solana) em vez de keccak256.
- Taxas muito baixas e confirmação rápida, bom para muitos lotes.
- Assinatura Ed25519 no ESP32 fica natural no futuro (mesmo algoritmo das chaves Solana).
- Fase 2: créditos como SPL Token-2022 (mint por lote, burn na aposentadoria) em vez de ERC-1155.
- Curva de aprendizado maior que Solidity; o ambiente (Rust, Solana CLI, Anchor) precisa estar instalado nas máquinas da equipe.

## Atualização (05/12/2026)

A demo roda num **nó Solana local** (`solana-test-validator`), não na devnet. O faucet da devnet bloqueou o airdrop por limite de IP e o deploy do programa (261 KB) precisa de ~4 SOL. O programa, as contas e as transações são os mesmos; o backend e o `registry-admin` aceitam `-u devnet` / `CLUSTER=devnet` se a equipe conseguir SOL depois.
