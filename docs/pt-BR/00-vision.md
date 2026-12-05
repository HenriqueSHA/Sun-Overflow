# 00 — Visão: Sun Overflow

> Hackathon FACS · Unifacs · 04/12/2026 · Tema: Smart City (subtema a divulgar)
> Nome: **Sun Overflow**
> Artifact (one-pager): https://claude.ai/artifact/Ai2HGBYvQjk4P9YnfxG2yX

## Em uma frase
Usar melhor cada kWh limpo da cidade e provar isso com dados confiáveis: a energia solar que sobra nos telhados é medida por IoT, registrada em blockchain e transformada em créditos de carbono rastreáveis, que a prefeitura usa para provar que a cidade gera energia limpa; o excedente físico abastece bancos de baterias da rede pública.

## Proposta de serviço: Prefeitura Carbono Zero
A prefeitura implanta uma **política de carbono zero**: toda a energia que ela consome passa a ser de carbono zero.
- **Quem consome**: frota de **ônibus elétricos**, escolas, órgãos públicos e postos de saúde.
- **De onde vem a energia**: a prefeitura **contrata geração de sistemas fotovoltaicos instalados em comunidades**, como já acontece em comunidades do Rio de Janeiro (ex.: Revolusolar, na Babilônia e no Chapéu-Mangueira; conferir na pesquisa).
- **O excedente** dessa geração comunitária, medido e comprovado, **gera créditos de carbono para a prefeitura**.
- **Pergunta-chave**: os ônibus elétricos podem ser recarregados com geração limpa contratada pela própria prefeitura? (issue de pesquisa sobre a recarga em Salvador)
- Efeito social: renda e energia para as comunidades que hospedam as usinas.

## Roadmap
- **Fase 1 (MVP / demo)**: monitoramento IoT da geração e do excedente, registro on-chain das medições (Merkle root de cada lote numa testnet; ver `04-architecture.md`), painel da prefeitura com o consumo dos prédios e da frota coberto por energia limpa e os créditos de carbono gerados.
- **Fase 2**: tokens de crédito de carbono em blockchain e contratos inteligentes (emissão, comércio e aposentadoria dos créditos), marketplace e bancos de baterias.

## Pilares
1. **Energia e eficiência (foco principal)**: o excedente deixa de ser invisível e desperdiçado; é armazenado e usado na iluminação pública. Eficiência também em detectar painel rendendo abaixo do esperado, orientar o uso no pico solar e aliviar a rede no horário de pico com as baterias.
2. **Sustentabilidade (consequência)**: incentivo a mais telhados solares; energia limpa vira créditos de carbono e certificados de energia renovável (I-REC).
3. **Confiança nos dados (diferencial)**: medição na fonte, registro on-chain e rastreabilidade tornam a prova de energia limpa auditável.

## Dados gerados
Geração e consumo das **casas participantes** (com painel e kit IoT), em tempo real. Não é o consumo da cidade inteira; é um mapa da geração distribuída que cresce com a adesão.

## Problema
- Casas com painel solar geram mais do que consomem em boa parte do dia, mas o excedente não vira prova nem ativo ambiental.
- Prefeituras precisam comprovar redução de emissões e dependem de estimativas e autodeclaração.
- O mercado de créditos de carbono sofre com desconfiança: dupla contagem, dados não auditáveis, pouca rastreabilidade.

## Solução (fluxo)
1. **Medir**: sensores IoT medem geração e consumo em tempo real (o kit da equipe já existe).
2. **Detectar**: o sistema identifica quando a geração passa o consumo e mede o excedente.
3. **Registrar**: lotes de medições viram uma Merkle tree e o root de cada lote é gravado on-chain já na demo (fase 1).
4. **Em paralelo, a partir do lote registrado**:
   - **Validar créditos de carbono**: kWh limpo × fator de margem combinada do SIN (MCTI, do mês da medição) = tCO₂e evitado → crédito de carbono (tokenizado na fase 2).
   - **Redirecionar a energia**: o excedente vai para o banco de baterias do governo, que abastece serviços públicos (iluminação, semáforos, prédios).
5. **Comercializar**: depois dos créditos validados, energia e créditos de carbono são comercializados.

## Público
- Moradores com painel solar (geradores).
- Prefeitura (usuária principal dos créditos e dos dados; cliente B2G).
- Empresas (compradoras de créditos para ESG).
- População (beneficiada pela iluminação limpa e pelo portal de transparência).

## Objetivo de hoje
POC/demo funcionando (IoT real → excedente → registro on-chain (Merkle root por lote) → painel da prefeitura com consumo coberto por energia limpa e créditos; blockchain, marketplace e baterias como fase 2) + pitch de vendas com slides, animações, narração e vídeos do protótipo.

## Fora do escopo (hoje)
- Tokens de crédito em blockchain e contratos de emissão, comércio e aposentadoria (fase 2; na demo, só o contrato de registro dos lotes).
- Certificação oficial de créditos (I-REC ou padrão de carbono). Na demo, os créditos de carbono são simulados a partir das medições; o registro on-chain é real.
- Venda P2P real de energia (depende de regulação da ANEEL).
- Banco de baterias físico.

## Pontos de atenção
- A matriz brasileira já é limpa (fator médio do SIN ~0,02–0,03 tCO₂/MWh em 2025; para créditos usamos a margem combinada do MCTI, que é maior, valores de 2026 a carregar): receita só com carbono é pequena. O valor está em I-REC, comprovação para a prefeitura, agregação em escala e uso público da energia.
- LGPD: dados de consumo doméstico são pessoais.
- Números de mercado e custos são estimativas; conferir antes dos slides.
