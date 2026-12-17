# ADR-0027: Week context may use the user-owned LLM, per run

- Date: 2026-12-05
- Status: Accepted (asked by the owner on 2026-12-05 with spec 0138: the
  option exists and is off by default)
- Amends ADR-0024 ("only to generate a meeting title"), as spec 0108 did
  for summaries.

## Context

Spec 0138 turns text the person writes or pastes about their week into
activities, people and a note. A local, rule-based extraction handles
structured notes (tables, checklists, headings) well and prose poorly. The
app already has one path for language work: the owner's model reached over
SSH (ADR-0024). The text here is personal and names third parties, so it
must not leave the computer by default.

## Decision

The week step may send the person's text to the configured title model,
only when the title model is on and the person checks "Usar o modelo em
<target>" in that run. The checkbox starts unchecked every time.

1. Same transport and host as ADR-0024; no other host, no fallback.
2. At most 1500 tokens of text per request; long text becomes several
   requests.
3. The answer is a proposal shown in the review (spec 0138 P4); nothing is
   saved until the person confirms each item.
4. A failure keeps the local extraction and says the model was not used.
5. Logs never contain the text or the answer.

## Consequences

- **+** Prose about the week becomes useful items without a local LLM.
- **+** The default path stays entirely local.
- **−** When checked, the week's text exists briefly on the owner's Mac,
  under that server's own logging (as with titles and summaries).
