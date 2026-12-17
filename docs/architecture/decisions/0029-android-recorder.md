# 0029 Offline Android capture and USB handoff

| Client | Screen-off capture | Maintenance |
| --- | --- | --- |
| Native Kotlin (chosen) | AudioRecord in a microphone foreground service | One Android lifecycle and no WebView bridge |
| [Tauri mobile](https://v2.tauri.app/develop/plugins/develop-mobile/) | Still needs a native service and audio callbacks | Reusable UI, additional plugin and Rust build |

| Transfer | Trade-off |
| --- | --- |
| USB file transfer (chosen) | Explicit export and file selection, no pairing or network exposure |
| Synced folder | Another daemon, permissions and partial-file handling on both devices |
| Local network with QR pairing | Fewer taps, requires temporary listener, authenticated encryption and retries |

Start while visible, following [Android foreground service rules](https://developer.android.com/about/versions/14/changes/fgs-types-required).
[Audio priority](https://developer.android.com/media/platform/sharing-audio-input)
can silence ordinary apps during calls. Check [background limits](https://www.samsung.com/us/support/answer/ANS10003442/)
on hardware. Keep the append-only private PCM even if public export fails.

The WAV has a standard 36-byte RIFF/PCM prefix, a CX01 chunk (480 bytes of
space-padded UTF-8 JSON with id, title and started epoch seconds, then 32
bytes of SHA-256 over padded JSON and PCM), then the data chunk. This
detects damage, not authorship. Import only files explicitly selected.
Use the recording UUID as meeting ID. Normalize into the existing version 1
capture layout with a sparse, explicitly synthetic silent output track and
empty timing journal. The desktop backlog reads two fixed-header tracks.
This costs additional logical space but keeps speech processing unchanged.

[Recorder notes](../../specs/0143-recorder-notes.md) extend the CX01 JSON
with an optional notes string. Use the existing chunk size field for the
space-padded JSON length (480 to 65,536 bytes, even) plus the 32-byte hash.
Notes use at least 482 bytes so old receivers reject them. Unannotated
recordings keep the original layout. Hash the same bytes
on both routes. Never mutate the phone snapshot after capture. Reserve
nonblank notes as the initial body of the existing session note intent.
