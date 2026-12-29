# Coxinha

> Crispy outside, tasty inside. Your local-first second brain with AI.

**Bot-less** desktop notetaker with meeting recording, transcription,
and personal memory. Runs 100% locally, works offline, tray-resident
with instant startup.

## The problem

A corporate-shaped work day is: meeting, context switch, meeting,
quick note, meeting, follow-up, meeting. Without a fast way to
capture notes and turn meetings into searchable memory, the
"second brain" stays a fantasy — raw material leaks into Slack
threads, half-notes in OneNote, and transcripts stuck inside some
SaaS you don't own.

Two problems have to be solved **together**, because solving only
one doesn't move the needle: a note-taking tool fast enough to use
mid-meeting, **and** a meeting recorder that actually feeds the
same tool.

## Editors — why the obvious choices don't fit

| Tool | Deal-breaker |
|---|---|
| Notion | Cloud-first, proprietary schema, slow cold start, vendor lock-in |
| Obsidian | Great vault, but no built-in meeting recording or AI summary — an ecosystem of plugins you assemble and maintain yourself |
| Logseq | Local and open, but block-centric UX is niche, sluggish on Windows, no meeting recorder |
| Apple Notes / OneNote | Tied to a single ecosystem, proprietary format, zero local control |
| Roam Research | Cloud-only subscription, slow, data lives on someone else's servers |
| Bear | Markdown-ish but locks you to Apple, no AI |
| VS Code + Markdown | Fast and local, but no slash menu, no backlinks UX, no image paste — a text editor, not a note tool |

## Meeting tools — same story

| Tool | Deal-breaker |
|---|---|
| Fathom | Bot joins the call (visible to everyone), cloud transcription, your audio leaves your machine |
| Granola | Bot-less, but summarization is cloud; Mac-first, Windows lags; subscription |
| Otter.ai | Everything lives in their cloud; subscription |
| Fireflies | Bot-based, cloud-only, subscription |
| Read.ai / Krisp | Cloud-first, locked to specific conferencing tools |
| MS Copilot for Teams | Only Teams, enterprise licensing, data stays in the MS 365 silo |
| Meetily | Closest match — open, local, bot-less — but young and limited; no vault of its own |
| AiNotes | Open and local, but the Python sidecar adds +200MB and is painful to bundle on Windows |

## What Coxinha is

The intersection of both problems, solved together:

- **Bot-less, local-first meeting capture** — mic + system loopback
  mixed into a 16kHz WAV, transcribed by `whisper-rs` or Parakeet,
  diarized by `pyannote-rs`. Nothing leaves the machine.
- **Notion-like editor** that opens in <50ms via tray shortcut,
  stores plain Markdown under `~/coxinha/`, and stays compatible
  with Obsidian or VS Code opening the exact same files.
- **One vault for both surfaces** — meeting summaries land as
  Markdown next to your notes, searchable by SQLite FTS5, linkable
  via wiki-links, summarized by your LLM of choice (local Ollama,
  Claude API, whatever you point it at).

Windows-first. Keyboard-first. Tray-resident. MIT-licensed.
Subscription: none.

## Where this is going

F1 is a notetaker + bot-less meeting recorder. The architecture
underneath is deliberately a **layered knowledge system**, so the
same pipeline that ingests a markdown note today can feed a richer
reasoning loop tomorrow without a rewrite.

```
Inputs → Raw → Processing → Knowledge (truth) → Graph → Reasoning
                                   │
                                   ↓
                          Memory (AI-derived, suggestion)
                                   │
                                   ↓
                    Outputs: search · related · insights · actions
                                   │
                                   ↓
                            Agents (MCP / API / CLI)
```

Two invariants survive across every phase:

- **Knowledge is the source of truth.** Plain files under
  `~/coxinha/` — markdown notes, meeting recordings + transcripts,
  canvases, attachments. The SQLite index (`notes_fts`, `links`,
  `meetings`, …) is a derived view that must always be rebuildable
  from the files.
- **Memory is derived, never authoritative.** Facts, preferences,
  decisions, and embeddings Coxinha learns over time are labelled
  as *suggestions* and kept separate from the source corpus. A user
  can reject a memory; nothing in the app can reject a note the
  user actually wrote.

The memory layer arrives in F4 (see [phases](./docs/specs/README.md#phases)),
drawing from projects in the Hindsight / memory-palace space:
extract structured facts from the knowledge corpus, keep them
linked to their source documents, and surface them as hints on the
margins of relevant notes — never as ground truth.

Today maps onto the diagram cleanly: `notes` + `meetings` + future
`canvases` are the knowledge; wiki-links (`[[…]]`) + tags form the
graph; FTS5 search + related-content are the first outputs. See
[ADR-0015](./docs/architecture/decisions/0015-layered-knowledge-memory.md)
for the decision in full, and [`docs/specs/`](./docs/specs/) for
the per-feature plan.

## Features (F1 — MVP)

- ⚡ Tray-resident; `Ctrl+Alt+N` opens the app in <50ms
- 📝 Notion-like editor (BlockNote + shadcn) with image paste
- 💾 Notes stored as Markdown on disk (`~/coxinha/`)
- 🎙️ Detects active Teams/Meet/Zoom calls and offers to record
- 🎧 Records mic + system audio (WASAPI loopback)
- 🧠 Local transcription: Parakeet (ONNX) or Whisper (CUDA)
- 🗣️ Local diarization: pyannote-rs or speakrs
- 📄 Summarization via Claude, local Ollama, or other APIs

## Quick start

### Prerequisites

- Windows 11 (primary target) or macOS/Linux (experimental)
- Rust stable (1.88+) — `rustup update` if you haven't lately
- Node.js 20+
- pnpm (`npm i -g pnpm`)
- **Dev:** WSL2 Ubuntu (recommended, Rust builds 2-3x faster)
- (Optional) CUDA Toolkit 12+ for GPU acceleration
- (Optional) Ollama running locally for offline summarization

### Development

```bash
# Clone + deps
git clone <repo>
cd coxinha
pnpm install

# Download models (Parakeet INT8 + pyannote segmentation)
./scripts/download-models.sh

# Run in dev mode (hot reload)
pnpm tauri dev
```

First Rust build takes 3-5 minutes (compiles whisper.cpp and
downloads ONNX Runtime). Incremental builds ~10s.

### Release build

```bash
# CPU only
pnpm tauri build

# With GPU acceleration
pnpm tauri build --features cuda
```

Produces `src-tauri/target/release/bundle/` with `.msi` and `.exe`.

### Running via WSL2 + Windows

The project compiles inside WSL2 (Linux), but the Windows Tauri
binary must be built on Windows (WebView2, WASAPI). Workflow:

- **Dev:** `pnpm tauri dev` inside WSL for fast iteration (runs as
  a Linux GUI via WSLg)
- **Windows build:** via GitHub Actions (`release.yml`) or running
  `pnpm tauri build` directly from PowerShell

## Structure

- [docs/architecture/overview.md](./docs/architecture/overview.md) — modules, flows, IPC
- [docs/architecture/decisions/](./docs/architecture/decisions/) — ADRs (one per choice)
- [docs/architecture/conventions.md](./docs/architecture/conventions.md) — code style
- [docs/specs/](./docs/specs/) — spec-driven design, one feature per file
- [Issues](https://github.com/rodolfocamara/coxinha/issues) — what is left to do
- [docs/lessons.md](./docs/lessons.md) — lessons learned
- [CONTRIBUTING.md](./CONTRIBUTING.md) — branch, commit, and PR conventions
- [CLAUDE.md](./CLAUDE.md) — minimum context for Claude Code

## Linux backups

[Back up and restore the meeting library and vault](docs/backup.md)
with a local snapshot and optional encrypted weekly archives.

## License

MIT — see [LICENSE](./LICENSE).
