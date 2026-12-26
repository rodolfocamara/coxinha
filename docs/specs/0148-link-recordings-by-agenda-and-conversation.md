# 0148 — Recordings link themselves to the calendar meeting

- **Phase:** F1
- **Depends on:** specs 0097, 0098, 0100, 0111, 0115
- **Relevant ADRs:** ADR-0015

## Why

A recording started without a calendar match keeps the title "Meeting in
<app>" until the owner answers "É esta reunião?" (spec 0100). Most owners
never answer, so most recordings stay unnamed. In many of them the agenda and
the conversation already agree on which meeting it is.

The match also depends on a fresh agenda. When the Outlook sign-in expires,
the background refresh fails quietly, and the rail still shows the time of the
last sync without its day, so nothing tells the owner that the agenda stopped.

## Scope

### In

- Linking without a question when the agenda and the conversation agree.
- Undoing that link.
- Telling the owner that the Outlook sign-in expired.

### Out

- Splitting a recording that holds several meetings (issue #25). A link names
  the recording after its main meeting.
- Naming a recording that has no calendar event.
- Naming voices. Invitees join the participants, as in spec 0100.
- Any network call or language model. The rule reads the local transcript.

This replaces spec 0100's non-goal "Changing anything without a confirmation"
for the case below only. Every other match is still a question.

## Behavior (acceptance)

### P1 When a recording links itself

All of these must hold:

- The session still has the automatic title "Meeting in <app>", in any locale
  the app ships and with an app the call detector names. A title typed by the owner or suggested from the transcript
  is never replaced.
- The proposal of spec 0100 exists, and its event covers the recording for at
  least 10 minutes and at least half of the event's own length.
- No other qualifying event overlaps the recording for more than half of that
  time. Two meetings competing for one recording is a question.
- No session was prepared for that event. Joining it (spec 0115 P3) retires a
  session, which an undo could not bring back.
- The conversation agrees. Between 5 minutes before and 5 minutes after the
  event, the transcript says at least two different terms among the first names
  of the invitees and the words of the title. With a single other invitee, that
  person's first name is enough. Terms have at least four letters; case and
  accents are ignored; the owner's own name and generic meeting words
  ("weekly", "alinhamento") do not count. The owner is the organizer of any
  event of theirs; without one, nothing links by itself.

An edit made while the pass runs wins. A link that cannot be written whole is
taken back. When the app closes halfway, the next pass finishes the link.

The link writes what "É essa reunião" writes: title, time and invitees.

### P2 Undo

- The peek of a linked recording says "Vínculo automático" with
  "Desfazer". Undo restores the previous title, time and participants, and the
  pair is not linked or proposed again.
- Undo restores only what the link wrote. A title, a time or a participant the
  owner changed after the link stays.
- A question already on screen when the pass links its recording can still be
  answered. "No" undoes the link, "yes" makes it the owner's, and another event
  replaces it.
- An automatic link is not joined to a session prepared later, so undo keeps
  working.

### P3 Expired sign-in

- When the background refresh fails because Outlook needs a new sign-in, the
  rail shows "A agenda parou de atualizar" with the day of the last sync and
  "Reconectar". It goes away after the next successful sync.
- The time of the last sync shows its day when it was not today.

## Design notes

- `src-tauri/src/library/calendar_auto.rs`: the pure rule, the pass and the
  undo. The pass runs inside `reconcile`, after every calendar refresh.
- `calendar-matches.json` gains `applied`: per session, the event, the title
  it received and the values it had before.
- Commands: `library_automatic_links` and `library_undo_automatic_link`.
- `Snapshot.needsReconnect` lives in memory. It is never read from the cache
  file.
