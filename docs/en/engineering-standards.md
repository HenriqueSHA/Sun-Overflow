# Engineering standards

> Portuguese version: [`docs/pt-BR/engineering-standards.md`](../pt-BR/engineering-standards.md)
> Applies to all Sun Overflow code, documentation and infrastructure. Step-by-step Git workflow: [`CONTRIBUTING.md`](../../CONTRIBUTING.md).
> Changed a standard? Update this file and the Portuguese version in the same PR.

## 1. Git

### Repository settings (already applied on GitHub)
| Item | Setting |
|---|---|
| Permanent branches | `main` (production / presentation) and `dev` (integration) |
| Protection | No direct pushes to `main` or `dev`; PR required with **1 approval** from someone else |
| Merge type | **Merge commit** only (squash and rebase disabled) to keep the history of small commits |
| Merge title | Uses the PR title |
| Work branches | Not deleted automatically; delete them once the change reaches `main` |
| Wiki | Disabled: all documentation lives in `docs/` |

### Rules summary
- **Issue → branch from `main` → commits → PR to `dev` → review → merge commit → release `dev → main`.**
- Branch: `type/short-description` (`feat/`, `fix/`, `docs/`, `refactor/`, `test/`, `chore/`, `hotfix/`), English, lowercase, hyphens.
- Commit: short imperative sentence, English, capitalized, no prefix, no trailing period (`Add batch anchoring`).
- PR: title `Type/subject` (`Feat/batch anchoring`); description with `Description`, `Issue(s)`, `Why`, `Changes`.
- Issue: imperative title, template filled in, type label + priority.
- Never: direct push to `main`/`dev`, `push --force` on a shared branch, committing secrets.

## 2. Versioning
- **SemVer** (`MAJOR.MINOR.PATCH`) starting at `v0.1.0`. Before `v1.0.0`, breaking changes bump MINOR.
- Every release is a `dev → main` PR titled `release: vX.Y.Z`, followed by a `vX.Y.Z` tag and a GitHub Release.
- `CHANGELOG.md` follows *Keep a Changelog*: each PR adds its line under `[Unreleased]` (Added, Changed, Fixed, Removed); on release the section becomes `[X.Y.Z] - YYYY-MM-DD`.
- On-chain program: each network's **program ID** is documented in `onchain/Anchor.toml` and `docs/*/setup.md`; a redeploy that changes accounts is a breaking change.

## 3. Code quality

### Rust (program and backend)
- Toolchain pinned in `onchain/rust-toolchain.toml` (Rust 1.89.0 with `rustfmt` and `clippy`). Don't change it without a PR.
- Before each commit:
  ```bash
  cargo fmt --all
  cargo clippy --all-targets -- -D warnings
  cargo test
  ```
- No `unwrap()`/`expect()` on production paths; use `Result` with typed errors (`thiserror` in libraries, `anyhow` in binaries).
- Log with `tracing`, never `println!` in a service.
- Naming: `snake_case` functions and variables, `CamelCase` types, `SCREAMING_SNAKE_CASE` constants. Code and comments in English.
- Small functions; comments explain **why**, not what.

### Anchor program (on-chain)
- Every account validated with Anchor constraints (`seeds`, `bump`, `has_one`, `constraint`), never loose manual checks.
- Errors with `#[error_code]` and clear messages.
- Arithmetic with `checked_add`/`checked_sub` (no silent overflow).
- Every relevant error path (unregistered device, unauthorized attestor, overlapping period) has a test.
- `anchor build` and the tests pass before the PR.

### Front end (dashboard)
- Standards defined together with the technology choice (issue #9). Minimum: formatter and linter configured in the repo and running in CI.

### Tests
- Every business rule has a test: batch energy calculation, Merkle tree and proof, simulated credits, program instructions.
- A fixed bug gets a test that reproduces it.

### Code review (the approver checks)
- [ ] The PR solves its issue and only that
- [ ] Build, lint and tests passing
- [ ] No secret, keypair or `.env` in the diff
- [ ] Clear names, no dead code
- [ ] Docs, `CHANGELOG.md` and both languages (pt and en) updated when the change affects usage, architecture or rules

### Definition of done
An issue is done when: acceptance criteria met, PR approved and merged into `dev`, tested together on `dev`, docs updated.

## 4. Infrastructure and environments
| Environment | Branch | Where it runs | Solana network |
|---|---|---|---|
| Local | your branch | your machine (`anchor test` with the local validator) | localnet |
| Staging | `dev` | demo laptop | **devnet** |
| Production (presentation) | `main` | demo laptop | **devnet** (mainnet out of scope for the hackathon) |

- **MQTT broker**: Mosquitto on the demo laptop; host and port come from environment variables, never hardcoded.
- **Configuration**: everything through environment variables; `.env.example` is versioned with sample values, `.env` never is.
- **Secrets**: Solana keypairs (`id.json`, backend and program keypairs) stay outside the repo (`~/.config/solana/`). If a secret leaks in a commit, tell the team and rotate it: deleting the commit is not enough.
- **Program deploy**: only from `main` or `dev`, by whoever holds the upgrade authority; a new program ID goes in a PR.
- **Personal data (LGPD)**: household consumption readings are personal data; the demo uses only the team's devices.

## 5. Engineering
- Every relevant decision becomes an **ADR** in `docs/*/decisions/ADR-NNNN-title.md` (context, options, decision, consequences), in Portuguese and English.
- Architecture lives in `docs/*/04-architecture.md` with Mermaid diagrams; update it when the code changes the design.
- Documentation is always bilingual, same file names in `docs/pt-BR/` and `docs/en/`.
- Repository layout:
  ```
  onchain/      Anchor program (Rust) and tests
  backend/      MQTT ingestor, batcher, anchoring and API (Rust)   — to be created
  dashboard/    city hall dashboard                                 — to be created
  docs/         vision, architecture, ADRs, research, pitch
  .github/      issue and PR templates, CI
  ```
