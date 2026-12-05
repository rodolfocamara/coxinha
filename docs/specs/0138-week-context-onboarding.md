# 0138 — "What happened this week?": start with context

Status: in-progress
Phase: F1
Date: 2026-12-05

## Why

On 2026-12-04 the owner's profile was wiped and the app restarted empty.
The owner still had a week of context: meetings with open items, people,
projects and commitments, written down outside the app (a Markdown file
with 42 meetings and their open items, recovered from agent histories).
Nothing in Coxinha could take that in. A new install has the same problem:
the first day starts from zero even though the person has a full week
behind them.

## Goal

A step "O que rolou na sua semana?" that takes free text, pasted notes or
text files, turns them into things the app already has (activities, people,
a note for the week, links to meetings) and saves only what the person
confirms.

## Non-goals

- New fields in the data model. Owner and due date have no field today
  (an activity is a board card backed by a Markdown note, spec 0096 P5);
  they are written as text lines in the activity's note. Real fields are a
  separate spec and an ADR (vault schema).
- Dictation inside the step. The app has no dictation yet (spec 0038 is a
  draft); the text box accepts what any system dictation tool types.
- `.docx` and `.pdf`. The app reads neither today; only `.md`, `.markdown`
  and `.txt` are accepted.
- Showing the step automatically to a profile that already has content.
- Creating calendar events, or sending anything to Outlook.

## Design

### P1 When it appears

- Automatically once, at startup, when the profile is empty: no notes, no
  meeting sessions and no people. A connected calendar does not count as
  content.
- The app records that it offered the step in `week-context.json` in the
  app data dir (`{ "offered": true }`) at the moment it opens it
  automatically. A wiped profile loses the file too, so a fresh profile
  sees the step again; a profile with content never does.
- Afterwards it is reachable from Hoje ("Contar a semana"), from Ajustes ›
  Armazenamento ("O que rolou na semana") and from the command palette.
- The step is a page (`/week`), not a modal: the rail and every other page
  stay one click away. "Pular" returns to Hoje and saves nothing.

### P2 Input

- One text box for typing or pasting. "Anexar arquivo" (and drop on the
  page) reads `.md`, `.markdown` and `.txt` files of at most 1 MB each and
  appends their text, each under a line with the file name. Other types are
  refused with a message naming the supported ones.
- The reference week is the ISO week (Monday to Sunday) of today; relative
  dates ("sexta", "amanhã", "07/12") resolve against today.
- "Organizar" runs the extraction (P3). Nothing is written while the person
  types, attaches or extracts.

### P3 Extraction

Local and deterministic by default, in the frontend:

- Markdown tables whose header names an owner column (quem, dono,
  responsável, owner, who) or a task column (o quê, tarefa, ação, pendência,
  what, task, action) become activities, one per row, with owner and due
  date (prazo, quando, data, due, deadline) when the row has them.
- Checklist lines (`- [x]`) become activities; checked lines (`- [x]`) do
  not.
- Bullets become activities when they sit under a heading that names tasks
  (pendências, tarefas, ações, próximos passos, to-do, action items, next
  steps) or under a dated heading (a meeting, whose bullets are usually its
  open items), or when they start with `Name:` where Name is a known person
  (existing, or found in a participants line or an owner column). Labels
  such as "Aberto:" are dropped from the title.
- Sentences elsewhere become activities when they carry a commitment
  ("vou", "preciso", "tenho que", "ficou de", "vai mandar", "TODO",
  "pendente", "I will", "need to", "follow up").
- "Participantes:" / "Participants:" lines and owner names give people.
  "Todos", "eu", "me" and similar are not people.
- A heading with a date (`### 04/12 14:00 · HUB IA`) is the context of the
  items under it: its date and title are kept with each item and used to
  find the meeting (P5).
- Due dates: `dd/mm`, `dd/mm/yyyy`, ISO dates; in a due column also weekday
  names and abbreviations (next occurrence), "hoje", "amanhã"; in running
  text those words count only after "até", "para", "by" and similar. A date
  after "desde", "em", "since" and similar is when something happened, not a
  deadline. A year is chosen so the date lands nearest to today.
- Duplicates (same normalized title) are merged.

Optionally, through the model the app already uses (ADR 0024, ADR 0027):
when the title model is on, the step shows a checkbox "Usar o modelo em
<target> para entender o texto corrido", off by default. When checked, the
text goes to that host in chunks of at most 1500 tokens; the answers are
parsed as a JSON list of activities and people and merged with the local
result. A model failure keeps the local result and says so. Without the
checkbox nothing leaves the computer.

### P4 Review

- Three groups: Atividades, Pessoas and Nota da semana, each with a count.
- Every activity shows its title (editable), owner (editable, with known
  people suggested), due date (date input), the meeting it belongs to (a
  select over this week's calendar events and meetings, P5) and where it
  came from (its heading or line). Each has "Incluir" (checkbox).
- Activities from the same heading are grouped; a group has "Incluir todas"
  / "Nenhuma".
- People show whether they already exist ("já cadastrada": never created
  again). New ones have "Incluir" and an editable name.
- The week note: editable title ("Semana de 30/11 a 06/12") and "Guardar o
  texto original na nota" (on by default).
- "Salvar" shows how many items will be saved. "Voltar" returns to the text
  with everything as it was. "Descartar" returns to Hoje and saves nothing.

### P5 Links to what exists

- People are matched to existing people by normalized name (accents and
  case ignored) and are not created twice.
- An item's heading date and title are matched against this week's calendar
  events (connected calendar) and meeting sessions: same day, and one title
  contains the other or they share at least half of the shorter one's words.
  The person can change or clear the choice.
- Saving an activity linked to a calendar event without a session creates
  the session from the event (title and times only, as in Reuniões), then
  links the activity to it (spec 0105 links).

### P6 Saving

Only after "Salvar":

1. New people, through the calendar import path (only names nobody has),
   with the consent origin "Citada por você no relato da semana".
2. One note per activity: `# Title`, then `- Dono: …`, `- Prazo: YYYY-MM-DD`,
   `- Reunião: …` when known, and a line saying it came from the week note.
3. A board area "Semana de dd/mm" with one card per activity, placed clear
   of existing items.
4. Links from each activity to its meeting session.
5. The week note: title, the list of saved activities and people and,
   when chosen, the original text under "Texto original".

The confirmed items are Knowledge (ADR 0015): the person reviewed and
accepted each one. A failure stops the sequence, keeps what was saved and
shows what is missing with "Tentar de novo" for the rest.

## Acceptance

- [x] An empty profile opens on the step once; the flag is written when it
      opens; a second start does not open it again.
- [x] A profile with notes, sessions or people never opens it automatically.
- [x] "Pular" and "Descartar" save nothing and return to Hoje.
- [x] Hoje, Ajustes › Armazenamento and the palette open the step.
- [x] `.md`/`.txt` files are read; other types are refused with a message.
- [x] Tables, checklists, task headings, `Name:` bullets, commitments,
      participants, dates and duplicates follow P3 (unit tests on synthetic
      input).
- [x] Nothing is written (notes, board, people, links, sessions) before
      "Salvar".
- [x] The review lists every extracted item with edit and discard; edits are
      what gets saved; discarded items are not saved.
- [x] Existing people are marked and not created again.
- [x] Saving creates the notes, the board area and cards, the people, the
      links and the week note.
- [x] The model checkbox appears only when the title model is on, is off by
      default, and no request is made without it.
- [x] Every control is reachable by keyboard and labelled; strings in pt-BR
      and en.

## Tests

- `src/features/weekContext/extract.test.ts`: P3 on synthetic input.
- `src/features/weekContext/WeekContextGate.test.tsx`: P1.
- `src/features/weekContext/WeekContextRoute.test.tsx`: P2, P4, P6, skip and
  discard, nothing saved before confirmation.
- `src-tauri/src/week_context/tests.rs`: the offered flag and the model
  prompt and answer parsing.
- Entry points: `HojeRoute.test.tsx`, `SettingsView.test.tsx`,
  `__root.test.tsx`.

Manual check (2026-12-05), browser with the mocked IPC of `tools/ui-preview`
and the owner's real recovered file (not in the repository): 41 meeting
blocks, 160 proposed activities, 32 people; nothing written before "Salvar";
an empty profile opens on the step, a populated one stays on Hoje.
