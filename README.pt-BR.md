# Sun Overflow

[English](README.md)

> Hackathon FACS · Unifacs · 04/12/2026 · Tema: **Smart City**

**Usar melhor cada kWh limpo da cidade e provar isso com dados confiáveis.**
A energia solar que sobra nos telhados é medida por IoT, registrada em blockchain e transformada em créditos de carbono rastreáveis, que a prefeitura usa para provar que a cidade gera energia limpa. O excedente físico abastece bancos de baterias da rede pública, como a iluminação das ruas.

📄 One-pager da ideia: [docs/artifacts/ideia-one-pager.html](docs/artifacts/ideia-one-pager.html) (versão publicada: https://claude.ai/artifact/Ai2HGBYvQjk4P9YnfxG2yX, peça acesso ao Henrique)

## Pilares
1. **Energia e eficiência** (foco): excedente armazenado e usado na rede pública; detecção de painel com baixo rendimento; alívio do pico.
2. **Sustentabilidade**: energia limpa vira créditos de carbono e certificados de energia renovável.
3. **Confiança nos dados** (diferencial): medição na fonte, registro on-chain e rastreabilidade.

## Como funciona
```
Sol → painel da casa → sensores IoT (geração e consumo)
  → excedente detectado → registro auditável (on-chain na fase 2)
  → crédito de carbono (tCO₂e) → prefeitura e marketplace
  → energia excedente → banco de baterias → iluminação pública
```

## Entregas de hoje
- POC/demo: IoT real → detecção de excedente → registro auditável → painel da prefeitura (prédios e frota de ônibus elétricos cobertos por energia limpa) com créditos. Blockchain, marketplace e baterias ficam para a fase 2.
- Pitch de vendas: slides, animações, narração e vídeos do protótipo.

## Documentação
| Arquivo | Conteúdo |
|---|---|
| [docs/pt-BR/00-vision.md](docs/pt-BR/00-vision.md) | Visão, problema, solução, público, escopo |
| [docs/pt-BR/01-brainstorm.md](docs/pt-BR/01-brainstorm.md) | Brainstorm completo por tema |
| [docs/references/](docs/references/) | Fotos do quadro e material bruto |
| [CONTRIBUTING.pt-BR.md](CONTRIBUTING.pt-BR.md) | **Como trabalhamos no Git** (leitura obrigatória) |
| [CHANGELOG.md](CHANGELOG.md) | Histórico de versões |

## Stack
A definir (IoT com ESP32 + MQTT, backend, contratos Solidity em testnet, painel web). Ver `docs/pt-BR/` quando a arquitetura for decidida.

## Equipe
Henrique e mais duas pessoas (adicionar nomes e GitHub).
