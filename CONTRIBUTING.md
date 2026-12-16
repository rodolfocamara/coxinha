# Contributing

Workflow, commits, and branches for Coxinha.

## Before opening a PR

1. Is there a spec under `docs/specs/` covering the change? If not,
   write it first. Specs carry no status: open work is an issue that
   links its specs.
2. Is it an architectural decision? Add or update an ADR under
   `docs/architecture/decisions/`.
3. First time touching a layer (Rust or frontend)? Skim
   `docs/architecture/conventions.md`.
4. Is everything you wrote fit for a public repo? See below.

## Public by default

Files, screenshots, commit messages, branch names, issues and pull requests are
public, and deleting them later does not take them back. Write specs and PRs
about the behaviour, with invented names. Turn a real case into a synthetic
fixture. The full rules are in [`CLAUDE.md`](./CLAUDE.md).

`scripts/check_public_text.py` looks for a private list of terms in files,
commits and PR text. CI runs it on every pull request. A pass means no listed
term was found, not that the text is safe.

## Branches

- `feat/<NNNN>-<slug>` — implements spec `NNNN` (e.g. `feat/0001-notes-crud`)
- `fix/<slug>` — bug fix without a new spec (e.g. `fix/shortcuts-block-on-panic`)
- `docs/<slug>` — documentation only
- `chore/<slug>` — build, deps, CI, tooling

## Commits — Conventional Commits, English imperative

Format: `<type>(<scope optional>): imperative description`

Types: `feat`, `fix`, `docs`, `refactor`, `test`, `chore`, `style`,
`perf`, `build`, `ci`.

Examples:

- `feat(notes): add create_note command`
- `fix(shortcuts): remove block_on that panicked in setup`
- `docs: reorganize docs into architecture and specs`
- `chore(deps): pin tauri-specta to 2.0.0-rc.21`

Description is imperative, lowercase, no trailing period. Body is
optional and explains the **why**, not the **what** (the diff shows
the what).

## Pull requests

- Title mirrors the main commit (same Conventional-Commits format)
- Body references the spec: `Ref: docs/specs/0001-notes.md`
- `Closes #N` when it finishes an issue. GitHub closes it when the change
  reaches `main`
- The checklist in `.github/PULL_REQUEST_TEMPLATE.md` must pass
- CI must be green before merge

## Merge

- Squash merge into `main` for a clean history
- Branch is deleted after merge

## Native release validation

For a directly built Linux desktop binary, embed the frontend explicitly.
The Linux release script enables Vulkan for local speech. See
[0144](docs/specs/0144-local-gpu-transcription.md) for prerequisites, CPU
builds and synthetic tests. Omit `vulkan` below for a portable build.

```sh
pnpm build
cargo build -p coxinha --bin coxinha --release --features 'local-processing stt-tagarela-shared vulkan tauri/custom-protocol'
```

Launch the candidate in an isolated profile and inspect a screenshot of its
loaded interface before changing the local launcher. Verify normal save-and-Quit
acknowledgement. A process reporting ready can still be waiting on the Vite dev
server when `tauri/custom-protocol` is missing. `scripts/build_release.py` enables
this feature in both its cargo and Tauri steps.
