# Contributing

[Português](CONTRIBUTING.pt-BR.md)

Team guide (3 people). Branches, commits, issues and PRs are **always in English**.

## Overview

```
main  (production: what goes on stage)
  └─► feat/excess-detection      (created from an up-to-date main)
        └─► PR to dev  ──►  dev (integration, tested together)
                              └─► PR dev → main (release)
```

- `main`: only receives what was tested on `dev` (or an urgent `hotfix/`). No direct pushes.
- `dev`: integration. Receives PRs from every work branch. No direct pushes.
- Every change starts from an **issue** and gets **its own branch** created from an up-to-date `main`.

## Step by step

1. **Issue**: use the Feature, Bug or Documentation template. Why, what changes, files, acceptance criteria.
2. **Branch from `main`**: `git switch main && git pull && git switch -c feat/excess-detection`.
   Name: `type/short-description`, no issue number. Types: `feat/`, `fix/`, `refactor/`, `docs/`, `test/`, `chore/`, `hotfix/`.
3. **Small commits**: one per logical change. Short imperative sentence, capitalized, **no type prefix**, no trailing period.
   Examples: `Add MQTT client for the sensor`, `Fix excess calculation when consumption is zero`, `Fix typo`.
4. **Before the PR**: `git fetch origin && git rebase origin/main`, then push. After rebasing a published branch, `git push --force-with-lease` on **your** branch only.
5. **PR to `dev`** (never `main`). Title `Type/subject` (`Feat/excess detection`, `Fix/MQTT reconnect`). Description sections, in order: `Description:`, `Issue(s):` (`#12` or `No issue`), `Why:`, `Changes:`. At least 1 approving review.
6. **Merge into `dev`** with a merge commit (no squash). Bugs found on `dev` are fixed in your branch or a new `fix/` branch, never directly on `dev`. Delete the branch only after it reaches `main`.
7. **Release**: PR `dev → main` titled `release: vX.Y.Z`, updated CHANGELOG, merge and tag.

## Team rules
- One branch per topic; agree who owns which folder to avoid conflicts.
- Small, frequent PRs.
- Never commit `.env`, private keys, passwords or tokens. Use `.env.example`.
- Docs live in `docs/pt-BR/` and `docs/en/` with the same file names; update both together.
