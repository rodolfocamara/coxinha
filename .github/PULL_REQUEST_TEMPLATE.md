## What

<!-- What does this PR do? 1-2 sentences. -->

## Why

<!-- The problem in general terms, without the real case behind it. -->

## How to test

<!-- Steps for reviewers to validate. -->

## Checklist

- [ ] `cargo fmt --all`
- [ ] `cargo clippy --workspace --all-targets`
- [ ] `cargo test --workspace`
- [ ] `pnpm typecheck`
- [ ] `pnpm test`
- [ ] `cargo test -p coxinha --no-default-features --test perf_smoke -- --nocapture` (perf budgets green)
- [ ] New feature: does a spec exist under `docs/specs/`?
- [ ] Architectural change: did I add or update an ADR under `docs/architecture/decisions/`?
- [ ] Broke the IPC API: did I run `pnpm tauri dev` to regenerate `bindings.ts`?
- [ ] No real names, companies, meetings, hosts or paths in files, screenshots, commits or this text (`scripts/check_public_text.py`)
