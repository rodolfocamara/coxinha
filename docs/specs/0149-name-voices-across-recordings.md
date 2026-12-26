# 0149 — Name voices across recordings

- **Phase:** F1
- **Depends on:** specs 0060, 0110, 0120, 0136
- **Relevant ADRs:** ADR-0015, ADR-0026

## Why

Voices are named one recording at a time, inside each meeting. The owner has to
remember which meetings still have unnamed voices and name the same person
again in each one. Raw audio is removed after the retention period, and a voice
that nobody can hear can no longer be named or remembered.

## Scope

### In

- One list of the unnamed voices of every recording that still has audio.
- Voices that sound alike shown as one entry, named with one confirmation.
- The day the audio is removed, on each recording.

### Out

- Suggesting who a voice is. Without a validated policy the name stays unknown
  (spec 0060); the owner listens and decides.
- Recordings whose audio was already removed.
- Changing a name already confirmed. That stays in the meeting.

## Behavior (acceptance)

### P1 What the list holds

- The latest finished processing of each recording whose audio is still there.
- A voice leaves the list once it is confirmed or marked "not a participant".
- Voices with less than 15 s of speech or 1% of their track are left out, and so
  is microphone bleed: the rules that fold speakers in the meeting (spec 0120 P5).
- A recording that cannot be read is skipped and counted, never hidden: the list
  says how many could not be read.

### P2 Voices that sound alike

- Each voice is the average of its 16 longest clean turns of at least 1 s. Two
  voices join when every pair across them has a cosine similarity of at least
  0.65 in the same embedding space.
- Two voices of the same recording and track never join: the processing already
  heard them as different people.
- A voice without clean turns is an entry of its own, heard by its longest turn.
- The grouping is a suggestion and says so. Every recording of the entry is
  visible, can be played, and can be unchecked before confirming.
- The threshold only decides what is shown together. It never names a voice.

### P3 Naming

- "Quem é?" offers the participants of the checked recordings first, then the
  known people, then a new person, as in spec 0110.
- Confirming names the voice in each checked recording and remembers it as in
  spec 0120. Unchecked recordings stay in the list.
- Nothing can be confirmed on a list that is loading or failed to reload.
- When one recording fails, the ones already named stay named, the error shows,
  and the rest stay in the list.
- "Não participa" marks the checked recordings.

### P4 Order and place

- Entries whose audio goes first come first. Kept audio comes last.
- Pessoas shows "Vozes sem nome" above the people, also when recordings could not
  be read. The list opens beside it.

## Design notes

- `coxinha-core/src/curation/inbox.rs`: a read-only query over the reports and
  the vectors already stored. No audio is read except the microphone levels. It
  runs on its own connections, off the library actor.
- Command `library_voice_inbox`. Confirming reuses `library_confirm_speaker` and
  `library_reject_speaker`.
