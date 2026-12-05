# Contributing

[Português](CONTRIBUTING.pt-BR.md)

Team guide (3 people). Versioning, code quality, infrastructure and engineering standards: [docs/en/engineering-standards.md](docs/en/engineering-standards.md). Branches, commits, issues and PRs are **always in English**.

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

1. **Issue**: nothing starts without one. Check existing issues and assign yourself; otherwise create one with a template:
   - **Feature** (`feature`), **Bug** (`fix`), **Documentation** (`docs`), **Research** (`research`).
   - Title: short imperative sentence, no prefix, no trailing period (`Set up a sources directory`, `Research Salvador electric bus charging`).
   - Fill every template section. Add the type label plus a priority (`priority:high`, `priority:medium`, `priority:low`).
   - One issue per small deliverable. It closes when its PR is merged into `dev` (`Closes #12` under `Issue(s):`).
   - Research results go to `docs/research/` (one file per topic, summary plus sources with title, link, organization, date and key data point), through a `docs/...` branch and a PR to `dev`.
2. **Branch from `main`**: `git switch main && git pull && git switch -c feat/excess-detection`.
   Name: `type/short-description`, English, lowercase, hyphen-separated, no issue number.
   Types: `feat/` (new feature), `fix/` (bug), `docs/` (docs and research), `refactor/`, `test/`, `chore/` (config, dependencies), `hotfix/` (urgent fix to `main`). One branch = one issue = one topic.
3. **Small commits**: one per logical change. Short imperative sentence, capitalized, **no type prefix**, no trailing period. It completes "If applied, this commit will...".
   Examples: `Add MQTT client for the sensor`, `Fix excess calculation when consumption is zero`, `Add sources on peak-hour curtailment`, `Fix typo`.
   Avoid: `wip`, `update`, `feat: add stuff`, `Added sensor.`. Optional body for the why: `git commit -m "Subject" -m "Body"`.
4. **Before the PR**: `git fetch origin && git rebase origin/main`, then push. After rebasing a published branch, `git push --force-with-lease` on **your** branch only.
5. **PR to `dev`** (never `main`). Title `Type/subject` (`Feat/excess detection`, `Fix/MQTT reconnect`). Description sections, in order: `Description:`, `Issue(s):` (`#12` or `No issue`), `Why:`, `Changes:`. At least 1 approving review.
6. **Merge into `dev`** with a merge commit (no squash). Bugs found on `dev` are fixed in your branch or a new `fix/` branch, never directly on `dev`. Delete the branch only after it reaches `main`.
7. **Release**: PR `dev → main` titled `release: vX.Y.Z`, updated CHANGELOG, merge and tag.

## Branch protection (configured on GitHub)
- `main` and `dev` reject direct pushes. Everything goes through a PR.
- Every PR needs 1 approval from another team member; authors don't approve their own PRs.

## Team rules
- One branch per topic; agree who owns which folder to avoid conflicts.
- Small, frequent PRs.
- Never commit `.env`, private keys, passwords or tokens. Use `.env.example`.
- Docs live in `docs/pt-BR/` and `docs/en/` with the same file names; update both together.
