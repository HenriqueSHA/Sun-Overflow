# Padrões de engenharia

> Versão em inglês: [`docs/en/engineering-standards.md`](../en/engineering-standards.md)
> Vale para todo o código, documentação e infraestrutura do Sun Overflow. Fluxo do Git passo a passo: [`CONTRIBUTING.pt-BR.md`](../../CONTRIBUTING.pt-BR.md).
> Mudou um padrão? Atualize este arquivo e a versão em inglês no mesmo PR.

## 1. Git

### Configuração do repositório (já feita no GitHub)
| Item | Configuração |
|---|---|
| Branches permanentes | `main` (produção / apresentação) e `dev` (integração) |
| Proteção | `main` e `dev` sem push direto; PR obrigatório com **1 aprovação** de outra pessoa |
| Tipo de merge | Só **merge commit** (squash e rebase desligados), para manter o histórico de commits pequenos |
| Título do merge | Usa o título do PR |
| Branches de trabalho | Não são apagadas automaticamente; apague depois que a mudança chegar à `main` |
| Wiki | Desligada: toda a documentação fica em `docs/` |

### Resumo das regras
- **Issue → branch a partir da `main` → commits → PR para a `dev` → review → merge commit → release `dev → main`.**
- Branch: `tipo/descricao-curta` (`feat/`, `fix/`, `docs/`, `refactor/`, `test/`, `chore/`, `hotfix/`), inglês, minúsculas, hífen.
- Commit: frase curta no imperativo, inglês, maiúscula, sem prefixo, sem ponto final (`Add batch anchoring`).
- PR: título `Tipo/assunto` (`Feat/batch anchoring`); descrição com `Description`, `Issue(s)`, `Why`, `Changes`.
- Issue: título no imperativo, modelo preenchido, label de tipo + prioridade.
- Nunca: push direto na `main`/`dev`, `push --force` em branch compartilhada, commit de segredo.

## 2. Versionamento
- **SemVer** (`MAJOR.MINOR.PATCH`) a partir de `v0.1.0`. Antes de `v1.0.0`, mudanças incompatíveis sobem o MINOR.
- Toda release é um PR `dev → main` com título `release: vX.Y.Z`, seguido de tag `vX.Y.Z` e GitHub Release.
- `CHANGELOG.md` no formato *Keep a Changelog*: cada PR adiciona sua linha em `[Unreleased]` (Added, Changed, Fixed, Removed); na release, a seção vira `[X.Y.Z] - AAAA-MM-DD`.
- Programa on-chain: o **program ID** de cada rede fica documentado em `onchain/Anchor.toml` e em `docs/*/setup.md`; um redeploy com mudança de contas é mudança incompatível.

## 3. Qualidade de código

### Rust (programa e backend)
- Toolchain fixa em `onchain/rust-toolchain.toml` (Rust 1.89.0, com `rustfmt` e `clippy`). Não troque a versão sem PR.
- Antes de cada commit:
  ```bash
  cargo fmt --all
  cargo clippy --all-targets -- -D warnings
  cargo test
  ```
- Sem `unwrap()`/`expect()` em caminho de produção; use `Result` com erros tipados (`thiserror` em bibliotecas, `anyhow` em binários).
- Logs com `tracing`, nunca `println!` em serviço.
- Nomes: `snake_case` para funções e variáveis, `CamelCase` para tipos, constantes em `SCREAMING_SNAKE_CASE`. Código e comentários em inglês.
- Funções pequenas; comentário explica o **porquê**, não o quê.

### Programa Anchor (on-chain)
- Toda conta validada por constraints do Anchor (`seeds`, `bump`, `has_one`, `constraint`), nunca por checagem manual solta.
- Erros com `#[error_code]` e mensagens claras.
- Aritmética com `checked_add`/`checked_sub` (nada de overflow silencioso).
- Todo caminho de erro relevante (device não cadastrado, attestor não autorizado, período sobreposto) tem teste.
- `anchor build` e os testes passam antes do PR.

### Front-end (painel)
- Padrões definidos junto com a escolha da tecnologia (issue #9). Mínimo: formatter e linter configurados no repositório e rodando no CI.

### Testes
- Toda regra de negócio tem teste: cálculo de energia do lote, Merkle tree e prova, créditos simulados, instruções do programa.
- Bug corrigido ganha um teste que reproduz o bug.

### Revisão de código (quem aprova o PR confere)
- [ ] O PR resolve a issue e só ela
- [ ] Build, lint e testes passando
- [ ] Sem segredo, keypair ou `.env` no diff
- [ ] Nomes claros e sem código morto
- [ ] Docs, `CHANGELOG.md` e as duas versões (pt e en) atualizados quando a mudança afeta uso, arquitetura ou regras

### Definição de pronto
Uma issue está pronta quando: critério de aceite cumprido, PR aprovado e com merge na `dev`, testado junto com o resto na `dev`, docs atualizados.

## 4. Infraestrutura e ambientes
| Ambiente | Branch | Onde roda | Rede Solana |
|---|---|---|---|
| Local | sua branch | sua máquina (`anchor test` com validador local) | localnet |
| Staging | `dev` | notebook da demo | **devnet** |
| Produção (apresentação) | `main` | notebook da demo | **devnet** (mainnet fora do escopo do hackathon) |

- **Broker MQTT**: Mosquitto no notebook da demo; o endereço e a porta vêm de variável de ambiente, nunca fixos no código.
- **Configuração**: tudo por variável de ambiente; `.env.example` versionado com valores de exemplo, `.env` nunca.
- **Segredos**: keypairs Solana (`id.json`, keypair do backend e do programa) ficam fora do repositório (`~/.config/solana/`). Se um segredo vazar num commit, avise a equipe e gere outro: apagar o commit não basta.
- **Deploy do programa**: só a partir da `main` ou da `dev`, por quem tem a upgrade authority; o program ID novo entra num PR.
- **Dados pessoais (LGPD)**: leituras de consumo doméstico são dados pessoais; na demo use só dispositivos da equipe.

## 5. Engenharia
- Toda decisão relevante vira **ADR** em `docs/*/decisions/ADR-NNNN-titulo.md` (contexto, opções, decisão, consequências), em português e inglês.
- Arquitetura em `docs/*/04-architecture.md`, com diagramas Mermaid; atualize quando o código mudar o desenho.
- Documentação sempre bilíngue, mesmos nomes de arquivo em `docs/pt-BR/` e `docs/en/`.
- Organização do repositório:
  ```
  onchain/      programa Anchor (Rust) e testes
  backend/      ingestor MQTT, batcher, ancoragem e API (Rust)   — a criar
  dashboard/    painel da prefeitura                              — a criar
  docs/         visão, arquitetura, ADRs, pesquisa, pitch
  .github/      modelos de issue e PR, CI
  ```
