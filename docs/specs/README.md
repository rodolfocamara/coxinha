# Specs — Spec-Driven Design

One spec per feature. A spec captures **what** has to exist and
**how we'll know it's done** (acceptance). Technical **how** lives
in [`docs/architecture/`](../architecture/) (overview + ADRs).

Golden rule: **code is born from a spec, a spec is born from a
decision**. If a PR does not fit any spec, or a spec is missing,
either the spec needs writing or the PR is out of scope.

## Conventions

- 4-digit numbering: `0001-*.md`
- **Numbers reflect implementation order.** Spec `NNNN` is the
  `NNNN`-th thing we ship, period. No sub-phases, no "Foundation /
  Critical path / Polish" labels — order is the number.
- Don't renumber casually. A reshuffle happened once during the
  initial consolidation; going forward, new specs append, and a
  dropped or replaced feature keeps its slot, with a line at the top
  that says so.
- Phase declared in the header (F1, F1.5, F2, F3, F4)
- **Public text.** "Why" states the problem in general terms. No real names,
  companies, meetings or dates of real events.
- Small specs over giant ones. Past ~200 lines, split into sub-specs.

## Where the state lives

A spec says what has to exist. It has no status, because two places
drift apart.

- **Open work is an [issue](https://github.com/rodolfocamara/coxinha/issues)**
  that links its specs. To see what is left of a spec:
  `gh issue list --state all --search "0123"`.
- **No open issue** means that the spec is built, or that nobody plans to
  build it. An undecided spec has an issue with the `idea` label.
- A spec that no longer holds says so at the top: `Replaced by: 0123` or
  `Dropped: reason`.
- An acceptance box stays open until it is checked. A check that needs real
  use goes to an issue with the `verification` label.

## Phases

| Phase | Goal                                |
| ----- | ----------------------------------- |
| F1    | Local-first notes and meetings      |
| F1.5  | Rich blocks and everyday polish     |
| F2    | Optional sync between devices       |
| F3    | Calendars, tasks and other services |
| F4    | AI over the local library           |

## Index

| #                                                                        | Spec                                                                                          | Note                                                               |
| ------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------- | ------------------------------------------------------------------ |
| [0001](./0001-build-baseline.md)                                         | Build & dependency baseline                                                                   |                                                                    |
| [0002](./0002-testing-baseline.md)                                       | Testing & reliability baseline                                                                |                                                                    |
| [0003](./0003-cold-start-load.md)                                        | Cold-start and load benchmarks                                                                |                                                                    |
| [0004](./0004-db-migrations.md)                                          | Database migrations                                                                           |                                                                    |
| [0005](./0005-notes-and-search.md)                                       | Notes, daily notes, and search                                                                |                                                                    |
| [0006](./0006-app-shell.md)                                              | App shell — tray + auto-launch + global shortcuts                                             |                                                                    |
| [0007](./0007-recording-and-call-detection.md)                           | Recording & call detection                                                                    |                                                                    |
| [0008](./0008-meeting-pipeline.md)                                       | Meeting pipeline — transcribe + diarize + summarize                                           | Replaced by: 0059, 0097, 0098, 0099, 0101, 0108                    |
| [0009](./0009-meetings-list.md)                                          | Meetings list view                                                                            | Replaced by: 0096, 0107, 0109, 0126                                |
| [0010](./0010-settings-view.md)                                          | Settings view UI                                                                              | Replaced by: 0125, 0128, 0129                                      |
| [0011](./0011-mermaid-block.md)                                          | Mermaid block                                                                                 |                                                                    |
| [0012](./0012-excalidraw-block.md)                                       | Excalidraw block                                                                              |                                                                    |
| [0013](./0013-wiki-links.md)                                             | Wiki-links `[[note]]`                                                                         |                                                                    |
| [0014](./0014-tags-filter.md)                                            | Tags `#project` with filter                                                                   |                                                                    |
| [0015](./0015-vault-import.md)                                           | Vault import                                                                                  |                                                                    |
| [0016](./0016-backup-and-export.md)                                      | Vault backup & export                                                                         |                                                                    |
| [0017](./0017-installer-onboarding.md)                                   | Installer & first-run onboarding                                                              |                                                                    |
| [0018](./0018-external-edit-conflicts.md)                                | External edit conflict resolution                                                             |                                                                    |
| [0019](./0019-sync-backend.md)                                           | Sync backend (Axum + Postgres)                                                                |                                                                    |
| [0020](./0020-sync-client.md)                                            | Sync client + WebSocket                                                                       |                                                                    |
| [0021](./0021-crdt-conflict.md)                                          | Conflict resolution (CRDT)                                                                    |                                                                    |
| [0022](./0022-web-read-ui.md)                                            | Read-mostly web UI                                                                            |                                                                    |
| [0023](./0023-auth.md)                                                   | Auth (Keycloak / JWT)                                                                         |                                                                    |
| [0024](./0024-oauth-microsoft.md)                                        | Microsoft Graph OAuth                                                                         |                                                                    |
| [0025](./0025-oauth-google.md)                                           | Google Calendar/Tasks OAuth                                                                   |                                                                    |
| [0026](./0026-tasks-sync.md)                                             | MS Todo / Google Tasks sync                                                                   |                                                                    |
| [0027](./0027-github-sync.md)                                            | GitHub PRs/issues sync                                                                        |                                                                    |
| [0028](./0028-azdo-sync.md)                                              | Azure DevOps sync                                                                             |                                                                    |
| [0029](./0029-unified-timeline.md)                                       | Unified daily timeline                                                                        | Replaced by: 0096                                                  |
| [0030](./0030-embeddings.md)                                             | Automatic embeddings                                                                          |                                                                    |
| [0031](./0031-vector-store.md)                                           | Embedded vector store                                                                         |                                                                    |
| [0032](./0032-chat-vault.md)                                             | Chat with the vault                                                                           |                                                                    |
| [0033](./0033-mcp-server.md)                                             | MCP server                                                                                    |                                                                    |
| [0034](./0034-long-term-memory.md)                                       | Long-term memories                                                                            |                                                                    |
| [0035](./0035-pre-meeting-briefing.md)                                   | Pre-meeting briefing                                                                          |                                                                    |
| [0036](./0036-auto-tag-link.md)                                          | Auto-tag + auto-link for new notes                                                            |                                                                    |
| [0037](./0037-obsidian-vault-adoption.md)                                | Obsidian vault adoption                                                                       |                                                                    |
| [0038](./0038-embedded-dictation.md)                                     | Embedded dictation (hold-to-talk STT anywhere)                                                |                                                                    |
| [0039](./0039-app-router-and-features.md)                                | App router + features layout refactor                                                         |                                                                    |
| [0040](./0040-shared-links.md)                                           | Shared links for notes and diagrams                                                           |                                                                    |
| [0041](./0041-workspaces-and-resource-types.md)                          | Workspaces and resource type taxonomy                                                         |                                                                    |
| [0042](./0042-ux-polish.md)                                              | UX polish — shortcut, empty state, UI primitives                                              | Replaced by: 0095, 0096, 0128                                      |
| [0043](./0043-command-palette.md)                                        | Command palette (`Ctrl+K`)                                                                    | Replaced by: 0096, 0122                                            |
| [0044](./0044-trash-and-restore.md)                                      | Trash with retention window                                                                   |                                                                    |
| [0045](./0045-nested-notes-tree.md)                                      | Nested notes tree in the sidebar                                                              | Dropped: 0096 replaced the sidebar it changes                      |
| [0046](./0046-focus-compact-mode.md)                                     | Focus / compact mode (Quick Capture ↔ Full shell)                                             | Dropped: 0096 replaced the shell it changes                        |
| [0047](./0047-voice-dictation-quick-capture.md)                          | Voice dictation in Quick Capture                                                              |                                                                    |
| [0048](./0048-calendar-integration.md)                                   | Calendar integration (Agenda + OS calendar)                                                   | Replaced by: 0104, 0107, 0115, 0137                                |
| [0049](./0049-semantic-link-suggestions.md)                              | Semantic link suggestions                                                                     |                                                                    |
| [0050](./0050-universal-slash-menu.md)                                   | Universal slash menu (commands beyond blocks)                                                 |                                                                    |
| [0051](./0051-ai-assistant-panel.md)                                     | AI Assistant panel                                                                            | Dropped: 0096 removed the panel it describes                       |
| [0052](./0052-mix-b-refined-shell.md)                                    | Mix B Refined shell (ChromeBar + StatusBar + always-visible AI rail)                          | Replaced by: 0096                                                  |
| [0053](./0053-meeting-alert-toast.md)                                    | Meeting-alert toast (2-minute heads-up)                                                       |                                                                    |
| [0054](./0054-recording-workspace.md)                                    | Recording workspace (live transcript + AI notes)                                              |                                                                    |
| [0055](./0055-note-lineage-tab.md)                                       | Note detail with lineage tab + right icon column                                              | Dropped: 0096 removed the panels it describes                      |
| [0057](./0057-app-shell-rebuild.md)                                      | App shell rebuild: three-column layout, Home landing, meeting-as-block                        | Replaced by: 0096                                                  |
| [0058](./0058-meeting-library.md)                                        | Biblioteca local de reuniões e memória de vozes                                               |                                                                    |
| [0059](./0059-local-meeting-processing.md)                               | Local post-meeting processing                                                                 |                                                                    |
| [0060](./0060-speaker-recognition-increment.md)                          | Local speaker recognition increment                                                           |                                                                    |
| [0061](./0061-desktop-usability-and-board.md)                            | Usable desktop, activity board, and Outlook agenda                                            | Partly replaced by: 0131 (closing the window hides it to the tray) |
| [0062](./0062-comfortable-board-and-system-theme.md)                     | Comfortable board and system theme                                                            | Replaced by: 0084, 0096, 0125                                      |
| [0063](./0063-integrated-window-chrome.md)                               | Integrated window chrome                                                                      |                                                                    |
| [0064](./0064-collapsible-workspace-sidebar.md)                          | Collapsible workspace sidebar                                                                 | Replaced by: 0096                                                  |
| [0065](./0065-dash-navigation-and-sana-content.md)                       | Dash navigation and Sana content                                                              | Replaced by: 0096                                                  |
| [0066](./0066-desktop-window-contract.md)                                | Desktop window contract                                                                       |                                                                    |
| [0067](./0067-rounded-native-window.md)                                  | Rounded native window                                                                         |                                                                    |
| [0068](./0068-meeting-sessions-and-activity-map.md)                      | Meeting sessions and activity map                                                             |                                                                    |
| [0069](./0069-stable-note-identity.md)                                   | Stable note identity and lossless metadata                                                    |                                                                    |
| [0070](./0070-session-foundation.md)                                     | Local session foundation                                                                      |                                                                    |
| [0071](./0071-session-workspace.md)                                      | Usable session workspace                                                                      |                                                                    |
| [0072](./0072-session-calendar-navigation.md)                            | Dated meeting navigation and transcript calendar                                              | Replaced by: 0104, 0107                                            |
| [0073](./0073-linux-desktop-identity.md)                                 | Linux desktop identity                                                                        |                                                                    |
| [0074](./0074-save-and-close.md)                                         | Save and close without routine confirmation                                                   |                                                                    |
| [0075](./0075-board-session-refinement.md)                               | Board editing and quiet session navigation                                                    | Replaced by: 0096, 0112                                            |
| [0076](./0076-opaque-search-dialog.md)                                   | Opaque search dialog                                                                          | Replaced by: 0096, 0122                                            |
| [0077](./0077-speaker-curation-workspace.md)                             | Session people and voices workspace                                                           |                                                                    |
| [0078](./0078-voice-curation-core.md)                                    | Bounded private voice curation core and IPC                                                   |                                                                    |
| [0079](./0079-public-cross-meeting-voice-evaluation.md)                  | Public cross-meeting voice evaluation                                                         |                                                                    |
| [0080](./0080-linux-native-audio-transport.md)                           | Linux native audio transport                                                                  |                                                                    |
| [0081](./0081-inline-activity-design.md)                                 | Inline activities and consistent desktop controls                                             |                                                                    |
| [0082](./0082-default-audio-devices.md)                                  | Default audio devices                                                                         |                                                                    |
| [0083](./0083-local-meeting-detection.md)                                | Local meeting detection                                                                       |                                                                    |
| [0084](./0084-freeform-activity-canvas.md)                               | Freeform activity canvas                                                                      |                                                                    |
| [0085](./0085-board-item-resizing.md)                                    | Board item resizing                                                                           |                                                                    |
| [0086](./0086-quiet-nodes-direct-capture.md)                             | Quiet activity nodes and direct recording consent                                             |                                                                    |
| [0087](./0087-meeting-boundaries-and-reversible-sessions.md)             | Meeting boundaries and reversible sessions                                                    |                                                                    |
| [0088](./0088-visible-local-processing.md)                               | Visible local processing lifecycle                                                            |                                                                    |
| [0089](./0089-local-incremental-transcription.md)                        | Local incremental transcription                                                               | Replaced by: 0097, 0098, 0099, 0116                                |
| [0090](./0090-recoverable-processing-publication.md)                     | Recoverable processing publication                                                            |                                                                    |
| [0091](./0091-recording-transparency-and-joint-playback.md)              | Recording transparency and joint playback                                                     |                                                                    |
| [0092](./0092-global-people-and-recording-controls.md)                   | Global people and visible recording controls                                                  |                                                                    |
| [0093](./0093-sidebar-recording-status.md)                               | Sidebar live recording pill and unified status                                                | Replaced by: 0096                                                  |
| [0094](./0094-meeting-end-prompt-and-simplification.md)                  | Meeting end/boundary prompt, focus bring-up and UI simplification                             | Replaced by: 0096, 0114, 0118                                      |
| [0095](./0095-ui-primitives-and-screen-standardization.md)               | UI primitives and screen standardization                                                      |                                                                    |
| [0096](./0096-frontend-redesign.md)                                      | Frontend redesign (Hoje, Reuniões, Workspace, one recorder)                                   |                                                                    |
| [0097](./0097-automatic-call-recording.md)                               | Automatic call recording, live transcript and meeting titles                                  |                                                                    |
| [0098](./0098-automatic-transcription-and-calendar-refresh.md)           | Automatic transcription of recordings, calendar refresh and icon pass                         |                                                                    |
| [0099](./0099-bundled-speech-models-and-automatic-speaker-separation.md) | Speech models without setup and automatic speaker separation                                  |                                                                    |
| [0100](./0100-match-recordings-to-calendar-events.md)                    | Match past recordings to calendar events                                                      |                                                                    |
| [0101](./0101-offline-speaker-clustering.md)                             | Offline speaker clustering and per-word attribution                                           |                                                                    |
| [0102](./0102-name-speakers-from-invitees.md)                            | Name speakers from the meeting's invitees                                                     |                                                                    |
| [0103](./0103-outlook-categories-and-colours.md)                         | Outlook categories and colours                                                                |                                                                    |
| [0104](./0104-week-view.md)                                              | Calendar views in Reuniões                                                                    |                                                                    |
| [0105](./0105-item-files-and-links.md)                                   | Files and links for meetings and activities                                                   |                                                                    |
| [0106](./0106-meetings-cli-and-skill.md)                                 | Meetings CLI and a Claude Code skill                                                          |                                                                    |
| [0107](./0107-reunioes-calendar-home.md)                                 | Reuniões as the calendar                                                                      |                                                                    |
| [0108](./0108-meeting-summaries.md)                                      | Meeting summaries                                                                             |                                                                    |
| [0109](./0109-transcript-reader.md)                                      | Transcript reader                                                                             |                                                                    |
| [0110](./0110-name-speakers-by-typing.md)                                | Name speakers by typing, and people from the calendar                                         |                                                                    |
| [0111](./0111-confirm-recordings-in-the-peek.md)                         | Confirm a recording's meeting in the peek                                                     |                                                                    |
| [0112](./0112-board-direct-editing.md)                                   | Board: rename, resize, delete and checklists on the canvas                                    |                                                                    |
| [0113](./0113-record-into-the-calendar-meeting.md)                       | Record a detected call into its calendar meeting                                              |                                                                    |
| [0114](./0114-notice-when-a-call-ends.md)                                | Notice when a detected call ends                                                              |                                                                    |
| [0115](./0115-one-agenda.md)                                             | One agenda: each meeting once, recordings at their real time                                  |                                                                    |
| [0116](./0116-multilingual-live-transcript.md)                           | Multilingual live transcript                                                                  |                                                                    |
| [0117](./0117-faces-for-people.md)                                       | Faces for people                                                                              |                                                                    |
| [0118](./0118-recording-ends-with-its-call.md)                           | A recording ends with its call                                                                |                                                                    |
| [0119](./0119-agenda-polish.md)                                          | Agenda polish: repairs without the view, recordings in view, Outlook's colours and time zones |                                                                    |
| [0120](./0120-voices-from-confirmations.md)                              | Voices from confirmations, and noise kept out of naming                                       |                                                                    |
| [0121](./0121-record-while-processing.md)                                | Record while the previous meeting is processing                                               |                                                                    |
| [0122](./0122-universal-search.md)                                       | Universal search                                                                              |                                                                    |
| [0123](./0123-settled-interruptions-and-zone-picker.md)                  | Settled interruptions, and time zones by country                                              |                                                                    |
| [0124](./0124-agenda-details-and-signals.md)                             | Agenda details and meeting signals                                                            |                                                                    |
| [0125](./0125-appearance-settings.md)                                    | Appearance: theme, colours, font size and language                                            |                                                                    |
| [0126](./0126-meeting-detail.md)                                         | Meeting detail as a reading panel                                                             |                                                                    |
| [0128](./0128-keyboard-shortcuts.md)                                     | One keyboard shortcut system                                                                  |                                                                    |
| [0129](./0129-settings-pages.md)                                         | Settings as pages: one section per route, grouped sidebar, find a setting                     |                                                                    |
| [0130](./0130-respond-to-invites.md)                                     | Respond to invites                                                                            |                                                                    |
| [0131](./0131-close-hides-to-tray.md)                                    | Close hides to the tray                                                                       |                                                                    |
| [0132](./0132-windows-validation-fixes.md)                               | Fixes from the first Windows validation                                                       |                                                                    |
| [0133](./0133-context-menus.md)                                          | Context menus                                                                                 |                                                                    |
| [0134](./0134-cli-live-transcript-and-grep.md)                           | CLI reads the live transcript, filters lines, prints local time                               |                                                                    |
| [0135](./0135-long-meetings-processing.md)                               | Meetings up to eight hours get speaker separation                                             |                                                                    |
| [0136](./0136-audio-retention-and-retranscription.md)                    | Audio kept for a set time, then removed; re-transcription from it                             |                                                                    |
| [0137](./0137-outlook-connect-without-setup.md)                          | Connecting Outlook needs no setup                                                             |                                                                    |
| [0138](./0138-week-context-onboarding.md)                                | "What happened this week?": start with context                                                |                                                                    |
| [0139](./0139-first-run-welcome.md)                                      | First run: a welcome on Today, setup in one click per step                                    |                                                                    |
| [0140](./0140-board-agent-threads.md)                                    | The board shows which agent works on each activity                                            |                                                                    |
| [0148](./0148-link-recordings-by-agenda-and-conversation.md)             | Recordings link themselves when the agenda and the conversation agree                         |                                                                    |
| [0149](./0149-name-voices-across-recordings.md)                          | One list of unnamed voices across recordings, named once                                      |                                                                    |

## Template

```md
# Spec NNNN: Short name

- **Phase:** F1 | F1.5 | F2 | F3 | F4
- **Owner:** name
- **Depends on:** links to other specs / ADRs
- **Relevant ADRs:** ADR-NNNN

## Why

User problem in 2-3 sentences. Link evidence when available.

## Scope

### In

- explicit list of what's included

### Out

- explicit list of what is NOT included (point to another spec if
  applicable)

## Behavior (acceptance)

Verifiable criteria. Use "Given / When / Then" or short imperatives.
Each bullet must be testable (manually or automated).

## Design notes

Affected modules, IPC commands, DB tables, vault paths. Keep short —
heavy detail belongs in `docs/architecture/`.

## Open questions

Pending decisions that block or shape the implementation.
```
