# 0139 — First run: a welcome on Today, setup in one click per step

Status: in-progress
Phase: F1
Date: 2026-12-05

## Why

A fresh install opened straight on "What happened this week?" (spec 0138)
with no word on what Coxinha is. Connecting Outlook took four clicks across
Settings, and recording needed knowing the Record button or the shortcut. A
review of the real app in a headless nested KWin (tools/ui-native) found
three layout faults as well:

- With the shortcut notice on screen, every page that fills the window was
  pushed down by the notice's height; on Workspace the zoom controls and the
  minimap fell below the window.
- The notice came back on every start, even after Dismiss.
- Maximized at 1920 × 1080, Today stayed a 940 px column with most of the
  window empty.

## Non-goals

- A multi-page wizard. Every step is optional and one click away on Today.
- Model downloads or microphone calibration (spec 0017 stays a draft).
- Showing agents or T3 Code threads on the board (separate proposal).

## Design

### P1 Welcome on Today

- Today shows a welcome panel above its grid while it is not hidden and at
  least one step is pending. "Hide" keeps it hidden on this computer
  (`localStorage` key `welcome.hidden`).
- The panel has a title, one sentence on what Coxinha does, a short looping
  demo of the app (animated WebP per UI language, recorded from fictional
  fixtures by `tools/ui-preview/welcome-demo.mjs`) and three steps:
  1. Tell what happened this week: opens the week step (spec 0138). Done once
     the step was opened (`week-context.json` `offered`).
  2. Connect Outlook: starts the sign-in at once (spec 0137), with the same
     errors as Settings. Done when an account is connected.
  3. Record a meeting: starts a recording at once, like Record, and names
     the global shortcut. Done when the library has a meeting.
- The demo pauses on request (a button) and is a still picture when the
  system asks for reduced motion.

### P2 The week step no longer opens by itself

- Spec 0138 P1 opened `/week` on an empty profile. The week step becomes
  the first welcome step instead, so the first screen says what the app is.
  Opening the step still records `offered`.

### P3 Shortcut notice

- The notice takes its own row and the page below gets the remaining
  height, so nothing is pushed out of the window.
- Dismiss is remembered for the same set of chords (`localStorage` key
  `shortcuts.notice.dismissed`); a different failing chord shows it again.

### P4 Wide windows

- Today's column grows to 1180 px when the window is at least 1440 px wide.

## Acceptance

1. An empty profile starts on Today with the welcome panel and three pending
   steps; `/week` does not open by itself. (UI)
2. Each step's button does its action in one click: opens `/week`, calls
   the Outlook sign-in, starts a recording. (UI)
3. A finished step shows as done; with all three done, or after Hide, the
   panel is gone and stays gone after a restart. (UI)
4. Reduced motion shows the still picture; the pause button stops the demo.
   (UI)
5. With the notice shown, a full-height page ends at the window's bottom
   edge. (native: tools/ui-native at 1200 × 800 and 800 × 600)
6. A dismissed notice stays hidden after a restart for the same chords and
   returns for a different set. (UI)
7. At 1920 × 1080 Today's column is wider than 940 px. (native)
