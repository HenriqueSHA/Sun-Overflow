# Como trabalhamos no Git

[English](CONTRIBUTING.md)

Guia da equipe (3 pessoas). Leia antes do primeiro commit. Branches, commits, issues e PRs são **sempre em inglês**; a conversa e os docs em português são livres.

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
Crie uma issue no GitHub (modelos Feature, Bug ou Documentation), em inglês: por quê, o que muda, arquivos, critério de aceite. Atribua a você.

### 2. Branch a partir da `main` atualizada
```bash
git switch main
git pull
git switch -c feat/excess-detection
```
Nome: `tipo/descricao-curta`, sem número de issue. Tipos: `feat/`, `fix/`, `refactor/`, `docs/`, `test/`, `chore/`, `hotfix/`.

### 3. Commits pequenos
Um commit por alteração lógica. Mensagem em inglês, frase curta no imperativo, primeira letra maiúscula, **sem prefixo** (`feat:`), sem ponto final.
```bash
git add src/sensor/reader.py
git commit -m "Add excess energy detection"
```
Bons exemplos: `Add MQTT client for the sensor`, `Fix excess calculation when consumption is zero`, `Document the on-chain registry`.
Evite: `ajustes`, `wip`, `feat: add stuff`, `update`.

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
