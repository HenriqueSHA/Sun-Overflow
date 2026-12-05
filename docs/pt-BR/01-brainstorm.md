# 01 — Brainstorm

Palavras-chave da equipe: créditos de carbono, registro on-chain, aquisição de dados IoT, monitoramento, rastreabilidade, governo, energia limpa, eficiência energética, banco de baterias, rede pública, comércio de energia.

Referências: `docs/references/quadro-ideia-energia-solar.jpg` (ideia escolhida) e `docs/references/quadro-ideia-palm-pay.jpg` (ideia alternativa: ID único do cidadão/turista por biometria da palma).

## 1. Aquisição de dados (IoT)
- Medir: geração (kWh), consumo, excedente, tensão, corrente, irradiação, temperatura do painel, estado da bateria.
- Hardware: kit da equipe (ex.: ESP32 + SCT-013/INA219/PZEM-004T); em produto real, leitura do inversor (Modbus/API).
- Transmissão: MQTT/HTTP via Wi-Fi; LoRaWAN em escala.
- Confiança na origem: cada sensor assina a leitura com chave própria.
- Antifraude: cruzar geração com irradiação da região (API de clima); geração à noite = suspeita.

## 2. Monitoramento
- Painel do morador: geração/consumo ao vivo, excedente, CO₂ evitado, créditos e valor em R$.
- Painel da prefeitura: mapa das casas geradoras, MWh por bairro, tCO₂e acumulado, meta climática.
- Alertas: excedente detectado, painel com baixo rendimento, sensor offline.
- Gamificação: ranking de bairros, selos, metas coletivas.

## 3. Registro on-chain e rastreabilidade
- Grava resumo por período (hash, kWh, ID do dispositivo, timestamp), não cada leitura.
- Merkle root por lote; qualquer leitura é provável depois.
- Rede: testnet (Polygon Amoy / Sepolia / Base Sepolia); no pitch, citar Drex como caminho com o governo.
- Cada crédito tem histórico completo (casa → sensor → medição → hash), com QR code.
- Crédito usado é aposentado (burn): sem dupla contagem.

## 4. Créditos de carbono
- kWh × fator de emissão do SIN (MCTI) = tCO₂e evitado.
- Token ERC-1155 ou ERC-20 por lote, com metadados de origem.
- Alternativa realista: I-REC (certificado de energia renovável), melhor para geração distribuída.
- Ciclo: medido → verificado → emitido → negociado → aposentado.
- Agregação de milhares de casas num lote certificável (pulo do gato do modelo).

## 5. Governo
- Prefeitura compensa emissões (frota, prédios, iluminação) e comprova metas (inventário, C40, ICLEI).
- Incentivo: IPTU verde ou crédito em serviços municipais.
- Portal público de transparência dos créditos.
- Dados confiáveis abrem portas para títulos verdes e financiamento climático.

## 6. Energia limpa e eficiência energética
- Recomendações de horário de uso (pico solar).
- Detecção de painel sujo/degradado pela queda de rendimento.
- Previsão de geração pelo clima para planejar o banco de baterias.
- Indicadores da cidade: % de energia limpa, redução da demanda de pico.

## 7. Banco de baterias e uso público
- Bancos comunitários em praças/subestações de bairro.
- Uso: iluminação pública, semáforos, abrigos de ônibus, câmeras.
- Resiliência em quedas de energia (hospitais, escolas, semáforos).
- Baterias de segunda vida (carros elétricos): economia circular e menor custo.

## 8. Comércio de energia e créditos
- Marketplace de créditos para empresas locais.
- P2P de energia como visão de futuro (sandbox regulatório da ANEEL).
- Repartição: morador + manutenção das baterias + taxa da plataforma.
- Preço dinâmico por horário, demanda e estoque da bateria.

## 9. Modelo de negócio
- B2G: SaaS para a prefeitura (painel, auditoria, gestão dos créditos).
- Taxa por transação no marketplace.
- Venda ou comodato do kit IoT (subsídio da prefeitura).
- Dados agregados e anonimizados (LGPD) para distribuidoras e planejamento urbano.

## 10. Ganchos para o pitch
- Brasil passou de 35 GW de geração solar distribuída (conferir número atual na ABSOLAR).
- "Cada telhado solar da cidade vira uma usina de créditos verificáveis."
- "Do telhado ao poste: o sol de hoje ilumina a rua à noite."
- Lei 15.042/2024 criou o mercado regulado de carbono (SBCE) — conferir antes de citar.
- "Usar melhor cada kWh limpo da cidade e provar isso com dados confiáveis."

## 11. Nomes possíveis
SolarChain, VoltaVerde, Excedente, CarbonoVivo, LuzComum, Telhado+, SolCred, GridProof.
