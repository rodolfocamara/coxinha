# Coxinha Recorder

Android 12+, microphone only. Ask participants before recording. Phone calls
and other apps can silence the microphone. The app pauses on call mode or
reported silence. Check the notification and resume explicitly.

## Build

Use JDK 17, Gradle 8.11.1 and the Android SDK with platform 35 and build
tools 35.0.0. Set ANDROID_HOME and run from the repository root.

```sh
gradle -p android testDebugUnitTest lintDebug assembleDebug assembleDebugAndroidTest
cargo build -p coxinha-core --bin coxinha-meetings
cargo test -p coxinha-core phone_
```

Install the debug APK from
`android/build/outputs/apk/debug/CoxinhaRecorder-debug.apk` through the
device file manager or run `adb install -r` with that path on a dedicated
test device. Use synthetic audio with debug builds.

## Record and receive by USB

1. Allow microphone and notifications. Check the device's background battery
   limits. Reserve at least 1.5 GB free for a two-hour recording and export.
2. From Meetings tap New recording. Optionally replace the timestamp with
   a title, then tap Record. The meter displays microphone peaks. Lock the
   screen, then unlock to pause or stop. Back shows history while recording.
   Tap Return to recording to continue taking notes.
   The two-hour limit counts captured samples. An interrupted recording
   appears in the list on relaunch. The last in-flight buffer can be lost.
3. Open a saved meeting and tap Export for Coxinha. The WAV in
   Download/Coxinha is a shared copy with the title inside it. Keep
   private recordings safe by keeping the app and its data installed.
   This version never deletes originals.
4. Choose USB file transfer. Copy the WAV to the computer and choose Import
   audio in a desktop build containing [0141](../docs/specs/0141-android-recorder.md).
   Leave the filename as the default title to use the title from the phone.
   If a copy fails, copy again and retry import. The desktop resumes from
   its own private staging file. A pending prefix remains there until retry.
5. The meeting opening confirms receipt on the computer. No signal is
   sent back to the phone. With local speech models and automatic backlog
   enabled, the idle worker transcribes and separates speakers. Summaries
   require an enabled desktop summary provider. Older desktop builds may
   import this as an ordinary WAV without deduplication or automatic processing.

## Personal notes

While recording or paused, type in Notes. Tap + Timestamp to append the
current position in the recording, excluding paused time. Wait for Saved
on device before closing the app. The editor accepts 8,192 UTF-16 units.
After stop or recovery, open the meeting to read the notes. Tap a timestamp
to move the playhead to that position. Press Play to listen. Playback reads
the local audio without making another copy. It stops when leaving the app
or meeting and is unavailable during recording. Make further edits in the
desktop meeting. Repeating a transfer keeps those edits.

Use a matching desktop build with [0143](../docs/specs/0143-recorder-notes.md).
The WAV contains readable Markdown in its metadata. Anyone with a USB copy
can read it. Cloud delivery encrypts the notes and audio together. The
desktop app publishes the note before confirming receipt. A standalone
CLI import reserves it for the next desktop opening of that library.

## Optional personal cloud delivery

The default is local. The USB export above stays available and is never
uploaded by the recorder. Delivery builds a separate encrypted snapshot
from the private recording. Budget another 691 MB for a two-hour snapshot.
The provider can observe file sizes and timing. Desktop processing still
uses the configured speech and summary providers. Leave remote summary
providers off for local processing only.

1. Use matching builds with [personal cloud support](../docs/specs/0147-personal-cloud.md).
   Under Settings › Integrations › Phone recordings choose storage. Select
   OneDrive, Google Drive or a dedicated HTTPS WebDAV collection. A build
   without defaults prompts for a [public client ID](cloud-setup.md).
   The desktop needs an unlocked system credential store. Sign in through
   the browser or provide the WebDAV URL, username and app password.
2. Choose Pair phone. On Android tap On device, then Scan pairing code.
   Grant camera access only for scanning, or enter the private text.
   The QR carries a decryption key. Only scan your own computer. Keep
   pairing data out of shared clipboards, screenshots and cloud backups.
   Hiding the code does not invalidate the key.
3. Use the same account on both devices. Google requires Play services
   and the corresponding signed Android registration. For WebDAV, check
   the server address before entering an app password. Use a dedicated
   account since the password may grant access outside the collection.
4. Choose Send per recording or enable automatic delivery for future
   finished recordings. Earlier and interrupted recordings require a manual
   send. Wi-Fi is the default. Mobile data is optional. Android schedules
   work when connectivity and battery policy allow it. Failed transfers
   retry. A valid session resumes at the server offset. An expired session
   restarts from the encrypted copy.
5. Leave the desktop running or start it later. Check inbox requests an
   immediate pass. Sent means the provider received the file. Received on
   computer requires an authenticated receipt after import. Neither status
   removes the private original. Both the phone and cloud retain data.
   Drive app data is hidden. The app does not reclaim cloud quota.
   Disconnect each side separately. Stopping reception keeps the desktop
   pairing key in the credential store for reconnecting. Disconnecting
   Android clears the queue. Resend pending recordings after reconnecting.

## Isolated smoke test

Boot a fresh API 35 emulator with host microphone disabled (`-no-audio`).
Use an English system image, an unlocked screen, 1080 by 2400 resolution
and density 340. With the APK and CLI built, set ANDROID_SERIAL to that
emulator and run `python3 android/smoke.py`. The script exercises the app,
a screen-off interval, timestamped notes, a simulated call, forced process
death, navigation, local playback, export and repeated CLI import into a
temporary profile. It never uses the desktop installation.
A short run verifies lifecycle behavior, not battery endurance.

For a manual check without the desktop UI, use a separate profile and an
explicit path to a synthetic export. The CLI verifies and lists the recording.
The automatic speech workers run in the desktop app only.

```sh
profile=$(mktemp -d)
target/debug/coxinha-meetings import-audio "$profile" "$(basename "$wav" .wav)" "$wav"
target/debug/coxinha-meetings list "$profile"
```

After the smoke test, run `python3 android/probe.py` with the same emulator
and the Android test APK built. This creates synthetic PCM, verifies the
persisted Wi-Fi job and Keystore, interrupts a simulated relay, restores
the session, then feeds the encrypted result to a Rust test in a temporary
library. It checks the note binding and preserves a desktop edit on replay.
The shared test vector checks both encryption and receipt formats.
The probe also simulates Drive and WebDAV requests, account mismatch,
partial files and authenticated receipts. No live sign-in is exercised.
For a provider check, pair a disposable account, record a synthetic signal
offline, reconnect and interrupt the transfer, then start the desktop.
Confirm one session, a receipt, and a retained local copy.
