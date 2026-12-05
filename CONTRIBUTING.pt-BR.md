# Como trabalhamos no Git

[English](CONTRIBUTING.md)

Guia da equipe (3 pessoas). Leia antes do primeiro commit. Padrões de versionamento, qualidade de código, infraestrutura e engenharia: [docs/pt-BR/engineering-standards.md](docs/pt-BR/engineering-standards.md). Branches, commits, issues e PRs são **sempre em inglês**; a conversa e os docs em português são livres.

## Visão geral

```
main  (produção: o que vai para a apresentação)
  └─► feat/excess-detection      (nasce da main atualizada)
        └─► PR para a dev  ──►  dev (integração: tudo junto, testado)
                                  └─► PR dev → main (release)
```

- `main`: só recebe o que foi testado na `dev` (ou um `hotfix/` urgente). Ninguém faz push direto.
- `dev`: integração. Recebe os PRs de todas as branches de trabalho. Ninguém faz push direto.
- Toda mudança nasce de uma **issue** e ganha uma **branch própria** criada a partir da `main` atualizada.

## Passo a passo de cada mudança

### 1. Issue
Nada começa sem issue. Antes de pegar uma tarefa:
1. Veja se já existe issue para ela em **Issues**. Se existir e estiver sem dono, atribua a você (**Assignees → assign yourself**). Se já tiver dono, combine no grupo antes de mexer.
2. Se não existir, crie com **New issue** e escolha o modelo:

| Modelo | Quando usar | Label |
|---|---|---|
| **Feature** | Funcionalidade nova ou melhoria | `feature` |
| **Bug** | Algo não funciona como deveria | `fix` |
| **Documentation** | Criar ou atualizar documentação | `docs` |
| **Research** | Buscar fontes, dados e referências (pitch, slides, mercado) | `research` |

**Como escrever a issue (sempre em inglês):**
- **Título**: frase curta no imperativo, sem prefixo e sem ponto final. Ex.: `Set up a sources directory`, `Add excess energy detection`, `Research Salvador electric bus charging`. Evite `feat: ...`, `Tarefa 1`, `ajustes`.
- **Corpo**: preencha todas as seções do modelo (por quê, o que muda ou o que pesquisar, arquivos, critério de aceite).
- **Labels**: a do tipo (acima) + prioridade (`priority:high`, `priority:medium`, `priority:low`).
- **Uma issue por entrega pequena**: se ela ficar grande, quebre em várias.
- A issue fecha quando o PR dela entra na `dev` (escreva `Closes #12` na seção `Issue(s):` do PR).

**Pesquisa também segue o fluxo**: o resultado vai para `docs/research/` (um arquivo por tema, resumo em português e lista de fontes com título, link, organização, data e o dado principal) numa branch `docs/...`, com PR para a `dev`.

### 2. Branch a partir da `main` atualizada
```bash
git switch main
git pull
git switch -c feat/excess-detection
```
Nome: `tipo/descricao-curta`, em inglês, minúsculas, palavras separadas por hífen, sem número de issue.

| Tipo | Para quê | Exemplo |
|---|---|---|
| `feat/` | Funcionalidade nova | `feat/excess-detection` |
| `fix/` | Correção de bug | `fix/mqtt-reconnect` |
| `docs/` | Documentação e pesquisa | `docs/peak-curtailment-sources` |
| `refactor/` | Reorganizar código sem mudar comportamento | `refactor/sensor-module` |
| `test/` | Testes | `test/excess-calculation` |
| `chore/` | Configuração, dependências, arquivos do repositório | `chore/add-eslint` |
| `hotfix/` | Correção urgente direto na `main` (só com o grupo de acordo) | `hotfix/demo-crash` |

Uma branch = uma issue = um assunto.

### 3. Commits pequenos
Um commit por alteração lógica. Mensagem em inglês, frase curta no imperativo, primeira letra maiúscula, **sem prefixo** (`feat:`), sem ponto final.
```bash
git add src/sensor/reader.py
git commit -m "Add excess energy detection"
```
Bons exemplos: `Add MQTT client for the sensor`, `Fix excess calculation when consumption is zero`, `Add sources on peak-hour curtailment`, `Fix typo`.
Evite: `ajustes`, `wip`, `feat: add stuff`, `update`, `Added sensor.` (passado e ponto final).

Dica: a mensagem completa a frase *"If applied, this commit will..."*. Ex.: "...**Add MQTT client for the sensor**".
O corpo é opcional; use quando o porquê não for óbvio:
```bash
git commit -m "Store readings in 15-minute batches" -m "One on-chain record per batch keeps transaction costs low."
```

### 4. Antes do PR: atualizar com a `main`
```bash
git fetch origin
git rebase origin/main
git push -u origin feat/excess-detection
```
(Depois de um rebase numa branch que já estava no GitHub: `git push --force-with-lease`. Só na **sua** branch, nunca na `dev` ou na `main`.)

### 5. Pull Request para a `dev`
- Base: **`dev`** (nunca a `main`).
- Título: `Tipo/assunto` → `Feat/excess detection`, `Fix/MQTT reconnect`, `Docs/pitch script`.
- Descrição (o modelo já vem preenchido):
  ```
  Description:
  Issue(s):   #12  (ou "No issue")
  Why:
  Changes:
  ```
- Peça review de pelo menos **1 colega**.

### 6. Merge na `dev`
- Com **merge commit** (botão "Create a merge commit"), **sem squash**, para manter o histórico.
- Teste a `dev` junto com o resto. Achou bug? Corrija na sua branch (ou numa `fix/` nova) e abra outro PR. Nunca corrija direto na `dev`.
- Só apague a branch depois que ela chegar à `main`.

### 7. Release (`dev` → `main`)
Quando a `dev` estiver validada pela equipe: PR `dev → main` com título `release: vX.Y.Z`, CHANGELOG atualizado, merge e tag.

## Proteção das branches (já configurada no GitHub)
- `main` e `dev` **não aceitam push direto**. Tudo entra por PR.
- Todo PR precisa de **1 aprovação** de outra pessoa da equipe. Quem abriu o PR não aprova o próprio.
- Revisor: leia o código ou o texto, teste se der, e use **Approve** ou **Request changes** com comentário objetivo.

## Regras de convivência (3 pessoas, 1 dia)
- **Cada um na sua branch**, cada branch com um assunto. Combine no grupo quem mexe em qual pasta para evitar conflito.
- Faça `git pull` na `main` antes de criar branch, e rebase antes de abrir PR.
- PR pequeno e frequente é melhor que um PR gigante no fim do dia.
- Nunca suba `.env`, chaves privadas, senhas ou tokens. Use `.env.example` com valores de exemplo.
- Documentação: `docs/pt-BR/` e `docs/en/` com os mesmos nomes de arquivo; atualizar as duas versões juntas.

## Comandos úteis
| Situação | Comando |
|---|---|
| Ver o que mudou | `git status` e `git diff` |
| Desfazer alterações não commitadas de um arquivo | `git restore caminho/arquivo` |
| Tirar arquivo do `git add` | `git restore --staged caminho/arquivo` |
| Corrigir a mensagem do último commit (ainda não enviado) | `git commit --amend` |
| Trazer as novidades da `main` para sua branch | `git fetch origin && git rebase origin/main` |
| Conflito no rebase | resolva os arquivos, `git add` neles, `git rebase --continue` |
