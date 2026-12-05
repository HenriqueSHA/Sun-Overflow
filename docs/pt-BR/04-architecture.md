# 04 — Arquitetura: registro on-chain das medições

> Status: validada pela equipe em 04/12/2026. Escopo: demo do hackathon (fase 1).
> Versão em inglês: [`docs/en/04-architecture.md`](../en/04-architecture.md)

## Resumo
O ESP32 lê o PZEM-004T e publica as leituras em JSON via MQTT. O backend guarda cada leitura com o seu hash, fecha lotes periódicos numa Merkle tree e grava só o **Merkle root** de cada lote num programa (smart contract) em **Rust/Anchor na Solana devnet**. O painel da prefeitura mostra energia, tCO₂e e lotes, e qualquer pessoa pode verificar que uma leitura faz parte de um lote gravado on-chain.

Mudança em relação à visão original: a **ancoragem do Merkle root on-chain entra na demo**. Tokens de crédito (SPL Token-2022), marketplace e baterias continuam na fase 2.

## Fluxo completo do negócio (definido pela equipe em 04/12/2026)

```mermaid
flowchart LR
  A[Medir<br/>IoT na usina] --> B[Detectar<br/>excedente]
  B --> C[Registrar on-chain<br/>lotes + Merkle root]
  C --> D[Validar créditos de carbono<br/>kWh × fator SIN = tCO2e]
  C --> E[Redirecionar o excedente<br/>para o banco de baterias do governo]
  E --> F[Serviços públicos<br/>iluminação, semáforos, prédios]
  D --> G[Comercializar<br/>energia e créditos de carbono]
  F --> G
```

1. **Registrar on-chain**: os lotes de leituras ficam gravados e verificáveis (detalhado abaixo).
2. **Em paralelo**, a partir do lote registrado:
   - **Validar créditos de carbono**: a energia limpa comprovada no lote vira tCO₂e evitado.
   - **Redirecionar a energia**: o excedente vai para o banco de baterias do governo, que abastece serviços públicos.
3. **Comercializar**: com os créditos validados, entram a venda de energia e de créditos de carbono.

Este documento detalha a parte técnica do passo 1. Os passos 2 e 3 dependem dele, porque todo crédito e toda energia negociada apontam para um lote registrado.

## Diagrama de componentes

```mermaid
flowchart LR
  subgraph Campo["Casa / usina comunitária"]
    PZEM[PZEM-004T<br/>V, A, W, kWh, Hz, FP] -->|UART| ESP[ESP32<br/>esp32-pzem004t-01]
  end

  ESP -->|"MQTT · JSON<br/>Wi-Fi · NTP"| BROKER[(Broker Mosquitto<br/>172.20.10.3:1883)]

  subgraph Backend["Backend (notebook da equipe)"]
    BROKER --> ING[Ingestor<br/>valida + guarda o payload bruto<br/>+ hash SHA-256]
    ING --> DB[(Banco<br/>leituras, lotes, provas)]
    DB --> BAT[Batcher<br/>a cada N min fecha um lote<br/>Merkle tree das leituras]
    BAT --> SIGN[Keypair do backend<br/>assina a transação]
  end

  SIGN -->|"anchor_batch(root, device, período, Wh)"| SC[[Programa Anchor<br/>energy_registry<br/>Solana devnet]]
  SC -->|evento BatchAnchored + assinatura da tx| DB

  DB --> API[API REST]
  API --> DASH[Painel da prefeitura<br/>kWh · tCO2e · lotes<br/>link pro explorer · verificar leitura]
  DASH -.->|consulta root on-chain| SC
```

## Payload do dispositivo (real, versão atual de 04/12/2026)

```json
// evento ao conectar no broker
{"device_id":"esp32-pzem004t-01","timestamp":"2026-12-04T23:18:59-03:00","event":"connected"}

// telemetria, a cada ~2 s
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

- Tópico MQTT: `pzem/dados` (o `device_id` vem no corpo).
- `event`: `connected` marca o dispositivo como online (não entra no lote); só `telemetry` entra na Merkle tree.
- Fluxo constante: uma leitura a cada ~2 s, ou ~30 por minuto por dispositivo.
- `energy_kwh` é **acumulado** pelo PZEM: a energia de um período é a diferença entre a última e a primeira leitura.
- O horário vem do NTP, configurado no ESP32.

## Fluxo de funcionamento

```mermaid
sequenceDiagram
  participant E as ESP32 + PZEM
  participant M as Broker MQTT
  participant B as Backend
  participant C as energy_registry (Solana devnet)
  participant P as Painel

  E->>M: publica leitura (JSON)
  M->>B: entrega leitura
  B->>B: valida, salva bytes brutos + SHA-256
  loop a cada N minutos
    B->>B: monta Merkle tree do lote, calcula energyWh
    B->>C: anchor_batch(device_id, root, start_ts, end_ts, energy_wh, count)
    C-->>B: evento BatchAnchored + assinatura da tx
  end
  P->>B: pede lotes, totais e prova de uma leitura
  B-->>P: dados + prova Merkle
  P->>C: lê a conta (PDA) do lote
  P->>P: confere a prova contra o root on-chain
```

1. **Medir**: o ESP32 publica a leitura no broker.
2. **Ingerir**: o backend separa por `event` (`connected` atualiza o status do dispositivo; `telemetry` segue), valida o schema e os limites (tensão, frequência, timestamp plausível) e salva **os bytes exatos recebidos** com o `SHA-256` deles. Hashear o payload bruto evita divergência de serialização na hora de reverificar.
3. **Fechar o lote**: a cada N minutos (na demo, 1 a 2 min), o backend monta a Merkle tree das leituras do período e calcula `energyWh = (energy_kwh final − energy_kwh inicial) × 1000`, `readingCount`, `startTs` e `endTs`.
4. **Ancorar**: o backend chama a instrução `anchor_batch` do programa. Só o resumo vai on-chain; valores em inteiros (Wh).
5. **Converter**: créditos de carbono **simulados** na demo (`tCO₂e = MWh × fator de emissão do SIN`), calculados fora do contrato e exibidos no painel (fase 2: mint de token SPL por lote e burn na aposentadoria).
6. **Auditar**: no painel, escolhe-se uma leitura; o backend gera a prova Merkle e o front a confere contra o root gravado na conta do lote na Solana.

## Programa Solana `energy_registry` (Rust + Anchor, mínimo)

Na Solana o estado fica em **contas**. Usamos PDAs (endereços derivados do programa) para que cada dispositivo e cada lote tenha um endereço previsível.

| Conta (PDA) | Seeds | Campos |
|---|---|---|
| `Registry` | `["registry"]` | `authority` (dono), `attestors: Vec<Pubkey>` (até 5) |
| `Device` | `["device", device_id]` | `device_id: [u8; 32]`, `last_end_ts: i64`, `batch_count: u64`, `total_wh: u64` |
| `Batch` | `["batch", device, batch_count]` | `merkle_root: [u8; 32]`, `start_ts`, `end_ts`, `energy_wh: u64`, `reading_count: u32` |

| Instrução / evento | Quem chama | O que faz |
|---|---|---|
| `initialize()` | dono | Cria o `Registry` |
| `set_attestor(pubkey, allowed)` | dono | Autoriza a keypair do backend a ancorar lotes |
| `register_device(device_id)` | dono | Cria a conta do sensor autorizado |
| `anchor_batch(merkle_root, start_ts, end_ts, energy_wh, reading_count)` | attestor | Cria a conta do lote; recusa período que começa antes do `last_end_ts` do device (evita dupla contagem) e atualiza os totais |
| `event BatchAnchored { device, batch, merkle_root, start_ts, end_ts, energy_wh }` | — | Alimenta o painel; a transação aparece no Solana Explorer (devnet) |

Custo: na devnet é grátis (SOL de faucet). Na mainnet, cada transação custa ~0,000005 SOL de taxa, e cada conta de lote prende ~0,002 SOL de *rent* (devolvido se a conta for fechada). Em escala, dá para guardar só o evento ou fechar contas antigas.

## Stack (decidida em 04/12/2026, ver ADR-0001)

| Parte | Escolha | Por quê |
|---|---|---|
| Programa on-chain | Rust + **Anchor** | Framework padrão da Solana: contas, validações e IDL gerados |
| Rede | **Solana devnet** | Gratuita (`solana airdrop`), confirmação em ~0,4 s, explorer bom |
| Hash e Merkle | SHA-256 + `rs_merkle` | SHA-256 é nativo na Solana e no Rust |
| Backend | Rust: `rumqttc` (MQTT) + `rs_merkle` + `anchor-client` + `rusqlite` | Uma linguagem do broker à blockchain, reaproveita os tipos do programa |
| Broker | Mosquitto no notebook | Já usado pelo ESP32 |
| Banco | SQLite (demo) | Zero configuração |
| Painel | A definir (web lendo a API e a conta do lote com `@solana/web3.js`) | O cliente TypeScript sai do IDL do Anchor |
| Tokens (fase 2) | SPL Token-2022 com metadados | Mint por lote, burn na aposentadoria do crédito |

## Decisões tomadas
- Só o Merkle root por lote vai on-chain, nunca cada leitura.
- Na demo, quem atesta os dados é a keypair do backend; o ESP32 ainda não assina as leituras. Evolução: o ESP32 assina com **Ed25519**, o mesmo algoritmo das chaves da Solana, e o programa confere com o programa nativo Ed25519.
- Créditos de carbono são **simulados** na demo: cálculo no painel, sem certificação nem token (tokenização na fase 2). O registro on-chain das medições é real.

## Em aberto
1. Painel: tecnologia do front (web em TypeScript ou Rust/WASM).
2. Intervalo do lote na demo.
3. Resolução da energia: o `energy_kwh` do PZEM sobe de 1 em 1 Wh. A ~30 W, um lote de 1 a 2 min tem 0 ou 1 Wh. Opções: lotes de 5 min, ou gravar em mWh integrando `power_w` no tempo (com o contador do PZEM como conferência).
4. Excedente: um PZEM mede um circuito só. Definir se este sensor está na geração ou na carga, e se o outro lado será um segundo PZEM ou valor simulado.
