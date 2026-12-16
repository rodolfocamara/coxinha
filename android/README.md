# Coxinha Recorder

Android 12+, microphone only. Ask participants before recording. Phone calls
and other apps can silence the microphone. The app pauses on call mode or
reported silence. Check the notification and resume explicitly.

## Build

Use JDK 17, Gradle 8.11.1 and the Android SDK with platform 35 and build
tools 35.0.0. Set ANDROID_HOME and run from the repository root.

```sh
gradle -p android testDebugUnitTest lintDebug assembleDebug
cargo build -p coxinha-core --bin coxinha-meetings
cargo test -p coxinha-core phone_
```

Install the debug APK from
`android/build/outputs/apk/debug/CoxinhaRecorder-debug.apk` through the
device file manager or run `adb install -r` with that path on a dedicated
test device. Use synthetic audio with debug builds.

## Record and receive

1. Allow microphone and notifications. Check the device's background battery
   limits. Reserve at least 1.5 GB free for a two-hour recording and export.
2. Enter a title, tap Record, lock the screen, then unlock to pause or stop.
   The two-hour limit counts captured samples. An interrupted recording
   appears in the list on relaunch. The last in-flight buffer can be lost.
3. Tap Export for Coxinha. The WAV in Download/Coxinha is a shared copy
   with the title inside it. Keep private recordings safe by keeping the
   app and its data installed. This version never deletes originals.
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

## Isolated smoke test

Boot a fresh API 35 emulator with host microphone disabled (`-no-audio`).
Use an English system image, an unlocked screen, 1080 by 2400 resolution
and density 340. With the APK and CLI built, set ANDROID_SERIAL to that
emulator and run `python3 android/smoke.py`. The script exercises the app,
a screen-off interval, a simulated call, forced process death, export and
repeated CLI import into a temporary profile. It never uses the desktop
installation. A short run verifies lifecycle behavior, not battery endurance.

For a manual check without the desktop UI, use a separate profile and an
explicit path to a synthetic export. The CLI verifies and lists the recording.
The automatic speech workers run in the desktop app only.

```sh
profile=$(mktemp -d)
target/debug/coxinha-meetings import-audio "$profile" "$(basename "$wav" .wav)" "$wav"
target/debug/coxinha-meetings list "$profile"
```
