# 0133 — Context menus

Status: implemented, native acceptance pending
Date: 2026-11-08

## Intent

Expose the app's existing actions from the secondary mouse gesture while keeping
its design system, primary controls, text editing and data protections intact.
The bounded design inventory and independent findings are in
`docs/reports/2026-11-08-context-menu-map.md`. That report is a historical source
snapshot; its hash auditor is not a CI check for later product changes.

## Interaction

One Radix ContextMenu provider resolves the nearest mounted action owner. Owners
attach metadata to existing elements instead of introducing layout wrappers.
Coordinates are converted by the canvas before creation. Keyboard context events
without coordinates anchor to the focused target. Empty time columns and month
cells are focusable; toolbar buttons remain the alternative for canvas creation.
The menu uses the Select's card, border, muted/foreground/destructive tokens,
radius, shadow and rem-based density. No theme, font or palette changes.

Inputs, textareas, contenteditable surfaces, selected text, links and audio/video
keep their native editing/selection/media menu. Other app surfaces suppress the
WebView's generic Reload/Back menu. Existing library menus, block toolbars and
select popups do not get another domain menu over them. Primary drag, resize,
canvas editing and grid creation reject a secondary gesture, including Ctrl-click
on macOS. There are no new global shortcuts.

Menus opened in a modal sheet portal inside its Dialog.Content, use the existing
Escape stack and return focus on dismissal. A chosen command can open its existing
form without the old menu stealing focus. Errors are shown in a small dismissible
alert in the same modal container. Clipboard or domain failures do not log content.

## Commands shipped

- Workspace: create note/activity/area at the pointer; open/focus the exact card,
  note, area or dependency; progress, kind, area and layer controls; note copy/link/
  duplication/trash; detach exact card or remove area while keeping note/children;
  undo restores incident edges and keeps intervening moves; minimap/zoom controls.
- Notes: existing page actions from the frame; colored notes get only supported
  note commands, raw content offers source copy; no new rich formatting that the
  Markdown serializer cannot preserve. Checklist overlay actions reuse the task
  identity and existing create/open callbacks.
- Meetings: shared commands in Hoje, day/week/month blocks, review rows, Now/Next,
  peek and detail; open notes/transcript/people/files, copy title, valid recording,
  join and Outlook actions. Capture initiation shares recordMeetingTarget with
  the existing detail button. Renaming, usefulness, response composition and
  categories are also available at their own property controls.
- Transcript and summary: copy text/citation, seek without implicit playback,
  correct a segment, copy or regenerate summary; version identity is in command
  IDs. Speaker lanes seek/copy their own speaker.
- People/voice: profile/name commands; sample playback/revocation flow; voice
  memory flow; identification opens the existing human confirmation and labels
  its voice-memory effect. No automatic learning by opening a menu.
- Attachments/references/links: existing open/folder/include/reference commands;
  managed-file removal opens the existing confirmation; reference/link removal
  preserves its target. Owner IDs are part of command IDs.
- Recording: active capture open/pause/resume/stop; detected-call record/details/
  ignore, auto-stop keep/stop and live transcript pause controls. Opening a menu
  does not reset a countdown or acknowledge a prompt.
- Settings/shell: copy displayed preference values; shortcut change/reset uses
  the existing save/conflict path; Outlook sync/configuration and navigation;
  native window controls; copying visible diagnostic information.

This is not implementation of speculative capabilities from the design inventory:
no new multi-selection, export formats, external deep links, deletion/merging of
people or recordings, permanent app ignore list, job cancellation or fixture-based
meeting blocks. Existing library editors and native tray/file dialogs retain
ownership of their UI. Configuration reset is exposed only where an existing
validated reset exists, not invented for all preferences.

## Safety and verification

Command IDs include the owner and, for transcripts, the processing version.
Execution resolves the current action again and ignores unmounted, missing or
newly-disabled targets. Secondary press never invokes the primary click handler.
Card detachment calls a separate operation from note trash. Voice revocation,
forgetting, file removal and Outlook response preserve the existing explicit
forms, reason requirements and review. Quit is unchanged.

Meaningful tests cover pointer target (including an SVG icon), no primary side
effect, selected/native text, stale command refusal, keyboard anchoring, Escape,
execution inside a modal, dismissing the review sheet before contextual navigation,
keeping navigation errors visible after its portal is removed, and detaching an unselected card with edge restoration.
Final native acceptance must include a screenshot, Workspace/note opening and
normal Quit with exit_complete before changing the local launcher. Native builds
must embed the frontend with tauri/custom-protocol.
