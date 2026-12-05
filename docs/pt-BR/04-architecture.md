# 04 — Arquitetura: registro on-chain das medições

> Status: validada pela equipe em 04/12/2026. Escopo: demo do hackathon (fase 1).
> Versão em inglês: [`docs/en/04-architecture.md`](../en/04-architecture.md)

## Resumo
O ESP32 lê o PZEM-004T e publica as leituras em JSON via MQTT. O backend guarda cada leitura com o seu hash, fecha lotes periódicos numa Merkle tree e grava só o **Merkle root** de cada lote num programa (smart contract) em **Rust/Anchor na Solana**, rodando num **nó local** (`solana-test-validator`) no notebook da equipe. O painel da prefeitura mostra energia, tCO₂e e lotes, e qualquer pessoa pode verificar que uma leitura faz parte de um lote gravado on-chain.

Mudança em relação à visão original: a **ancoragem do Merkle root on-chain entra na demo**. Tokens de crédito (SPL Token-2022), marketplace e baterias continuam na fase 2.

## Fluxo completo do negócio (definido pela equipe em 04/12/2026)

```mermaid
flowchart LR
  A[Medir<br/>IoT na usina] --> B[Detectar<br/>excedente]
  B --> C[Registrar on-chain<br/>lotes + Merkle root]
  C --> D[Validar créditos de carbono<br/>kWh × margem combinada SIN = tCO2e]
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

  ESP -->|"MQTT · JSON<br/>Wi-Fi · NTP"| BROKER[(Broker Mosquitto (Docker)<br/>notebook da demo :1883)]

  subgraph Backend["Backend (notebook da equipe)"]
    BROKER --> ING[Ingestor<br/>valida + guarda o payload bruto<br/>+ hash SHA-256]
    ING --> DB[(Banco<br/>leituras, lotes, provas)]
    DB --> BAT[Batcher<br/>a cada N min fecha um lote<br/>Merkle tree das leituras]
    BAT --> SIGN[Keypair do backend<br/>assina a transação]
  end

  SIGN -->|"anchor_batch(root, device, período, mWh)"| SC[[Programa Anchor<br/>energy_registry<br/>nó Solana local]]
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
  participant C as energy_registry (nó Solana local)
  participant P as Painel

  E->>M: publica leitura (JSON)
  M->>B: entrega leitura
  B->>B: valida, salva bytes brutos + SHA-256
  loop a cada N minutos
    B->>B: monta Merkle tree do lote, calcula energy_mwh
    B->>C: anchor_batch(device_id, root, start_ts, end_ts, energy_mwh, count)
    C-->>B: evento BatchAnchored + assinatura da tx
  end
  P->>B: pede lotes, totais e prova de uma leitura
  B-->>P: dados + prova Merkle
  P->>C: lê a conta (PDA) do lote
  P->>P: confere a prova contra o root on-chain
```

1. **Medir**: o ESP32 publica a leitura no broker.
2. **Ingerir**: o backend separa por `event` (`connected` atualiza o status do dispositivo; `telemetry` segue), valida o schema e os limites (tensão, frequência, timestamp plausível) e salva **os bytes exatos recebidos** com o `SHA-256` deles. Hashear o payload bruto evita divergência de serialização na hora de reverificar.
3. **Fechar o lote**: a cada N minutos (na demo, 1 a 2 min), o backend monta a Merkle tree das leituras do período e calcula `energy_mwh` (em **mWh**, integrando `power_w` no tempo, com o contador `energy_kwh` do PZEM como conferência), `reading_count`, `start_ts` e `end_ts`.
4. **Ancorar**: o backend chama a instrução `anchor_batch` do programa. Só o resumo vai on-chain; valores em inteiros (mWh).
5. **Converter**: créditos de carbono **simulados** na demo (`tCO₂e = MWh × fator de margem combinada do SIN, do mês do lote`), calculados fora do contrato e exibidos no painel (fase 2: mint de token SPL por lote e burn na aposentadoria).
6. **Auditar**: no painel, escolhe-se uma leitura; o backend gera a prova Merkle e o front a confere contra o root gravado na conta do lote na Solana.

## Programa Solana `energy_registry` (Rust + Anchor, mínimo)

Na Solana o estado fica em **contas**. Usamos PDAs (endereços derivados do programa) para que cada dispositivo e cada lote tenha um endereço previsível.

| Conta (PDA) | Seeds | Campos |
|---|---|---|
| `Registry` | `["registry"]` | `authority` (dono), `attestors: Vec<Pubkey>` (até 5) |
| `Device` | `["device", device_id]` | `registry`, `device_id: String` (≤ 32 bytes), `last_end_ts: i64`, `batch_count: u64`, `total_mwh: u64`, `total_readings: u64` |
| `Batch` | `["batch", device, batch_count (u64 LE)]` | `device`, `index: u64`, `merkle_root: [u8; 32]`, `start_ts`, `end_ts`, `energy_mwh: u64`, `reading_count: u32`, `attestor`, `anchored_at` |

| Instrução / evento | Quem chama | O que faz |
|---|---|---|
| `initialize()` | dono | Cria o `Registry` |
| `set_attestor(pubkey, allowed)` | dono | Autoriza a keypair do backend a ancorar lotes |
| `register_device(device_id)` | dono | Cria a conta do sensor autorizado |
| `anchor_batch(merkle_root, start_ts, end_ts, energy_mwh, reading_count)` | attestor | Cria a conta do lote; exige attestor autorizado, `end_ts > start_ts`, pelo menos uma leitura, root não nulo e `end_ts` até 5 min no futuro; recusa período que começa antes do `last_end_ts` do device (evita dupla contagem) e atualiza os totais |
| `event BatchAnchored { device, batch, index, merkle_root, start_ts, end_ts, energy_mwh, reading_count }` | — | Alimenta o painel; a transação aparece no Solana Explorer (devnet) |

Custo: na devnet é grátis (SOL de faucet). Na mainnet, cada transação custa ~0,000005 SOL de taxa, e cada conta de lote prende ~0,002 SOL de *rent* (devolvido se a conta for fechada). Em escala, dá para guardar só o evento ou fechar contas antigas.

## Stack (decidida em 04/12/2026, ver ADR-0001)

| Parte | Escolha | Por quê |
|---|---|---|
| Programa on-chain | Rust + **Anchor** | Framework padrão da Solana: contas, validações e IDL gerados |
| Rede | **Nó Solana local** (`solana-test-validator`) | Mesmo runtime da Solana, sem depender de faucet nem de internet. A devnet foi descartada em 05/12/2026: o faucet bloqueou o airdrop (limite por IP) e o deploy precisa de ~4 SOL. O código já aceita `CLUSTER=devnet` se isso mudar |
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

## Cálculo do CO₂ evitado (decidido em 05/12/2026)

Os créditos de carbono da demo são simulados, mas o cálculo segue a metodologia usada em projetos de energia renovável (MDL): o fator de **margem combinada** do SIN, publicado pelo MCTI.

```
EF_MC (tCO₂/MWh) = 0,75 × EF_MO (margem de operação, mensal) + 0,25 × EF_MC_constr (margem de construção, anual)
tCO₂e evitado    = energia do lote (MWh) × EF_MC do mês do lote
```

- **Por que margem combinada**: o crédito mede o que a geração solar **evitou**. Quem deixa de gerar na margem são as térmicas, não a média da rede. Os pesos 75/25 são os do MDL para solar e eólica.
- **Fator médio (inventário)**: usado só para outra conta, a do consumo da prefeitura (escopo 2), se o painel mostrar isso. Em 2025 ficou entre ~0,02 e 0,03 tCO₂/MWh.
- **Fator do mês certo**: cada lote usa o fator do mês do `start_ts`. Mês ainda não publicado usa o último disponível e aparece como "provisório".
- **Auditoria**: o lote guarda no banco o fator usado, o mês de referência e a fonte, para o número poder ser refeito depois.
- **Valores**: vêm das planilhas oficiais do MCTI (gov.br/mcti, fatores de emissão do SIN) e ficam em `onchain/backend/emission_factors.csv` (`month,om_tco2_mwh,bm_tco2_mwh,status,source`, com `status` = `official` ou `placeholder`). Hoje só há uma linha **placeholder** (0,04, o valor antigo); falta carregar os de 2026.
- **Atualizar**: editar o CSV e reiniciar o backend. Na inicialização ele recarrega a tabela `emission_factors` e recalcula os lotes sem fator ou com fator provisório; lotes com fator oficial não mudam.

## Implementação (pasta `onchain/`, 05/12/2026)

Workspace Anchor 0.32.1 com o programa em `onchain/programs/energy_registry/src/lib.rs` e testes de integração em Rust (`anchor-client`) em `onchain/tests/src/registry_flow.rs`.

- Program ID (localnet): `2scb9PfK91g33FRQEBg4MFJUzkpKmTijdKegf3m9vzmb`. A keypair do programa fica em `onchain/target/deploy/` (fora do Git); para todos da equipe usarem o mesmo ID, compartilhar esse arquivo por fora do repositório ou rodar `anchor keys sync` para gerar o próprio.
- O teste cobre: `initialize`, `set_attestor`, `register_device`, dois lotes seguidos, e recusa de período sobreposto, período vazio, lote sem leituras, root zerado, signer não autorizado e attestor revogado.

Rodar (precisa de Rust, Solana CLI 3.x e Anchor 0.32):

```bash
cd onchain
anchor build
anchor test            # sobe um solana-test-validator temporário, faz deploy e roda os testes
```

Nó local persistente (para o backend desenvolver contra ele):

```bash
solana-test-validator -r          # num terminal à parte; -r zera o ledger
cd onchain && anchor deploy       # cluster = localnet no Anchor.toml
```

Para a devnet: `solana config set -u devnet`, `solana airdrop 2`, e trocar `cluster = "devnet"` em `Anchor.toml` (seção `[programs.devnet]` com o mesmo ID).

### CLI de administração (`registry-admin`)

Prepara e inspeciona o programa sem precisar escrever transações à mão. Tudo é idempotente (pode rodar de novo).

```bash
cd onchain
cargo run -p registry-admin -- setup        # cria o registry, gera e financia a keypair do backend, autoriza ela e cadastra o esp32-pzem004t-01
cargo run -p registry-admin -- status       # registry, attestors, totais do device e últimos lotes
cargo run -p registry-admin -- demo-batch --energy-mwh 500   # ancora um lote falso (testar o painel sem o medidor)
```

- A keypair do backend fica em `~/.config/sun-overflow/backend.json` (fora do repositório); o backend usa esse arquivo para assinar o `anchor_batch`.
- Outros comandos: `init`, `set-attestor <pubkey> [--revoke]`, `register-device <id>`. Opções globais: `-u localnet|devnet|<url>` e `--wallet`.

### Backend (`sun-backend`, `onchain/backend/`)

Um binário Rust faz o caminho todo: broker → banco → Merkle → Solana → API. Testado ponta a ponta em 05/12/2026 com o simulador, o broker da equipe (172.20.10.3) e o validador local: lotes ancorados e prova Merkle conferida contra o root lido da conta on-chain.

| Parte | Arquivo | O que faz |
|---|---|---|
| Ingestor | `src/ingest.rs` | Assina `pzem/dados` (`rumqttc`), valida `device_id` (1 a 32 bytes) e faixas (tensão, corrente, potência, frequência, FP), grava os **bytes exatos** e o `SHA-256` no SQLite. `connected` vira evento; `telemetry` e `energy_reset` entram no lote; fora da faixa fica `rejected` com o motivo. Se o `timestamp` é `unsynced` ou está a mais de 5 min do relógio do servidor, usa o horário de recebimento (`ts_source = server`). Reassina o tópico a cada reconexão. |
| Batcher + Solana | `src/chain.rs` | A cada `BATCH_SECS` (padrão 60 s), por device: monta a Merkle tree (`rs_merkle`, SHA-256) das leituras pendentes, integra `power_w` no tempo (trapézio, lacunas limitadas a 10 s) para `energy_mwh`, guarda o contador do PZEM como conferência (ignora o salto negativo do reset) e chama `anchor_batch`. Só marca as leituras como `batched` depois que a transação confirma; se falhar, tenta de novo no próximo ciclo. Device não cadastrado on-chain gera um aviso com o comando para cadastrar. Roda numa thread própria porque o `anchor-client` bloqueante tem runtime Tokio próprio. |
| API | `src/api.rs` | `axum` na porta **8787** (CORS liberado; serve `backend/static/` em `/` quando o painel existir). |
| Simulador | `src/bin/simulator.rs` | Publica JSON igual ao do firmware (padrão `esp32-sim-01`, a cada 2 s). Plano B da demo sem o medidor. |

Endpoints:

| Rota | Retorno |
|---|---|
| `GET /api/summary` | Lotes, leituras ancoradas e pendentes, energia (mWh/kWh), tCO₂e e kgCO₂e evitados (somados lote a lote, cada um com o fator de margem combinada do seu mês), último fator carregado, nº de lotes com fator provisório, cluster e program ID. Cada lote em `/api/batches` traz `emission_factor` (mês, valor, provisório, fonte) e `avoided_kgco2e` |
| `GET /api/devices` | Cada device com última leitura, `online` (publicou nos últimos 15 s) e totais ancorados |
| `GET /api/readings?device=&limit=` | Últimas leituras (padrão 60), com payload bruto e hash |
| `GET /api/batches?device=&limit=` | Lotes com root, PDA, assinatura e link do Solana Explorer |
| `GET /api/batches/{id}` | Lote + leituras na ordem das folhas |
| `GET /api/readings/{id}/proof` | Prova Merkle (hashes, bytes, índice, total de folhas) conferida contra o root do banco |
| `GET /api/readings/{id}/verify` | Auditoria completa: lê o root na conta `Batch` on-chain e confere a prova contra ele (`verified: true`) |

Rodar a demo (cada comando num terminal, a partir de `onchain/`):

```bash
solana-test-validator -r
anchor deploy && cargo run -p registry-admin -- setup
cargo run -p sun-backend
```

- Simulador (opcional): `cargo run -p registry-admin -- register-device esp32-sim-01` uma vez, depois `cargo run -p sun-backend --bin simulator`.
- Configuração por variável de ambiente ou flag: `MQTT_HOST` (padrão `127.0.0.1`), `MQTT_PORT`, `MQTT_TOPIC`, `DB_PATH` (padrão `data/sun.db`, fora do Git), `CLUSTER` (`localnet`/`devnet`/URL), `BACKEND_KEY`, `BATCH_SECS`, `EMISSION_FACTORS_CSV` (padrão `backend/emission_factors.csv`), `API_ADDR`, `STATIC_DIR`.
- `-r` no validador zera o ledger: depois dele, rodar `anchor deploy` e `setup` de novo e apagar `data/sun.db` (os lotes do banco deixariam de existir on-chain).
- Limitação conhecida: a energia entre a última leitura de um lote e a primeira do seguinte (~2 s) não entra em nenhum lote.

### Broker local (Mosquitto em Docker, 05/12/2026)

Para reduzir os notebooks na apresentação, o broker roda no mesmo notebook do backend e do nó local.

- Subir: `docker compose -f infra/mosquitto/docker-compose.yml up -d` (reinicia sozinho com o Docker). Config em `infra/mosquitto/mosquitto.conf`: `listener 1883 0.0.0.0` e `allow_anonymous true` (só rede local da demo).
- Endereço para a ESP: **IP do notebook no hotspot (172.20.10.2 hoje), porta 1883**. O hotspot do iPhone pode trocar o IP; conferir com `ip -4 addr show wlp0s20f3` antes de gravar a ESP.
- Firmware: `MQTT_BROKER = "172.20.10.2"` (ESP regravada em 05/12/2026). Durante a troca, uma ponte temporária puxou `pzem/dados` do broker antigo (172.20.10.3); ela já foi removida. Se o IP mudar, dá para repetir a técnica com um bloco `connection` + `topic pzem/dados in 0` no `mosquitto.conf`.
- O backend, o simulador e o `mqtt-tap` usam `127.0.0.1:1883` por padrão. O `mqtt-tap` mostra o tráfego bruto do tópico, sem passar pelo backend.
- Logs do broker: `docker logs -f sun-mosquitto` (mostra cada cliente que conecta, inclusive a ESP).

### Painel (`onchain/backend/static/index.html`, 05/12/2026)

Página única em HTML + JavaScript puro, servida pelo próprio backend em **http://localhost:8787/** (sem build, sem dependências; só as fontes vêm do Google Fonts e têm alternativa local). Atualiza a cada 2 s pela API.

- **Fluxo animado**: Medidor IoT → Broker MQTT → Backend (SHA-256) → Lote Merkle → Registro on-chain. Um pulso amarelo percorre o fluxo a cada leitura e um verde a cada lote gravado.
- **Indicadores**: potência ao vivo (V, A, FP, Hz), energia comprovada on-chain (Wh), CO₂ evitado (g, com aviso de fator provisório enquanto não houver o valor do MCTI) e leituras auditáveis.
- **Gráfico** dos últimos 5 minutos de potência, com linhas verdes nas divisas dos lotes; contagem regressiva até o próximo lote; status do medidor (online quando publicou nos últimos 15 s).
- **Auditoria**: em cada lote, "Verificar" sorteia uma leitura e mostra o JSON bruto, o hash, o caminho na Merkle tree e o root gravado na conta do lote na Solana. **O navegador recalcula sozinho** o SHA-256 e o root (Web Crypto, mesmo algoritmo do `rs_merkle`) e compara com o root on-chain. "Simular adulteração" aumenta a potência da leitura em 50% e mostra a prova falhando.

## Em aberto
1. ~~Painel~~ **Resolvido (05/12/2026)**: HTML + JavaScript puro servido pelo backend (ver "Painel").
2. ~~Intervalo do lote na demo~~ **Resolvido (05/12/2026)**: 60 s por padrão (`BATCH_SECS`).
3. ~~Resolução da energia~~ **Resolvido (05/12/2026)**: o programa guarda energia em **mWh** (`energy_mwh: u64`), então lotes curtos não zeram. O backend integra `power_w` no tempo e usa o contador `energy_kwh` do PZEM (passo de 1 Wh) como conferência.
4. Carregar os fatores de margem de operação (mensais) e de construção (anual) de 2026 a partir das planilhas do MCTI.
5. Excedente: um PZEM mede um circuito só. Definir se este sensor está na geração ou na carga, e se o outro lado será um segundo PZEM ou valor simulado.
