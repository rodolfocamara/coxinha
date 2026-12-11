# Coxinha — Context for Claude Code

## Invariants (not negotiable without an ADR)

- **Hybrid truth (ADR-0018).** Notes remain Markdown with a rebuildable index.
  New meetings use immutable raw files/manifests plus canonical meetings.db;
  private/profiles.db holds confirmed voices. Never delete these as cache;
  processed audio tracks go only through the retention policy (ADR-0026).
- **Knowledge vs Memory.** User-authored + unambiguous-derived data
  lives in *Knowledge* (the vault files + SQLite view). AI-derived
  facts / preferences / embeddings live in *Memory* — always
  labelled as suggestion, always linked back to source, always
  dismissible. See
  [ADR-0015](./docs/architecture/decisions/0015-layered-knowledge-memory.md).
- **Linux + Windows.** Both are primary targets; hardware gates are separate.
- **Meetings first.** Independent library; note blocks are optional references.
- **Zero network in F1.** No sync, OAuth, analytics, or auto-update
  without explicit user opt-in.
- **Save and close (ADR-0020, ADR-0025).** Closing the window hides it to the tray, and everything keeps running. Only tray Quit saves, finalizes and exits, without a routine confirmation. Failures remain recoverable in a centered app dialog; discard requires an explicit warning.
- **Plain Markdown.** No proprietary note schema; any Markdown editor
  must open the vault.
- **i18n + a11y from day one.** No hardcoded UI strings; every
  interactive element is keyboard reachable and screen-reader
  friendly.
- **Specs ship with tests.** A spec is built only when its
  acceptance criteria are covered by tests — unit, integration, or
  UI smoke as appropriate. No spec lands in `main` with a green
  acceptance checklist but an empty test file.

## This repo is public

Everything here is public for good: files, screenshots, commit messages, branch
names, issues, and pull request titles and bodies.

- Never write real people, employers, clients, projects, meetings, calendar
  entries, transcripts, hosts, IPs or home paths. This includes evidence from
  the owner's own use.
- Specs, issues and PRs describe the behaviour, not the episode behind it:
  "Hebrew speech is lost in meetings that mix languages", not which meetings.
- A real case becomes a synthetic fixture that reproduces it. Screenshots come
  from `tools/ui-preview`, never from a real profile.
- The private side of a case lives as a draft item in the owner's private
  GitHub Project. Never convert a draft into an issue: write a new, clean one.
- Checks against real data run only on the owner's machine. In the PR, say what
  was checked and the result, nothing else.
- Before opening or editing a PR or issue, put the title and body in a file and
  run `python3 scripts/check_public_text.py --text <file>`. It only knows listed
  terms, so also reread the text for new names.

## Process

- A new feature is born from a written spec **before** any code.
- State lives in GitHub issues, never in the spec. Open work has an issue that
  links its specs. Open one with `gh issue create --project Projetos`, so that it
  shows on the owner's board, and put `Closes #N` in the PR that finishes it.
- Architectural decisions become ADRs.
- Code, commit, and PR conventions live elsewhere — consult them when
  editing or opening a PR, not preemptively.
- Build-build-build-STOP-refactor. A file around ~400 lines? Stop and
  refactor before adding more.
