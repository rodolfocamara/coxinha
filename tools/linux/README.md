# Coxinha local Discord exclusion

This is a machine-local Pulse/PipeWire adapter for the existing Linux launcher.
It does not replace the desktop binary, change the default audio device, move
playback streams, or edit recordings. The launcher's `host-bin` precedes PATH,
so its `pactl` and `parec` calls use this policy. Direct execution of the binary
with another PATH does not inherit the policy.

Install with `python3 tools/linux/install_discord_privacy.py <launcher-directory>`.
The installer refuses unrelated existing commands and unlike existing adapters.
The default local launcher directory is
`target/recognition-validation-20261023`.

## Protection

- Detector metadata excludes Discord identities, case-insensitively, including
  the desktop application's `Discord` binary in the `discord-nl` namespace.
  Client properties supplement stream properties when they are missing.
- Identifiable Discord browser streams exclude the entire matching audio PID,
  including its other tabs, from detection and output capture. This conservative
  rule cannot separate tabs sharing one audio process.
- Output capture monitors each eligible sink input separately and mixes only
  allowed streams on the selected output device. It never records the combined
  hardware monitor. Existing playback is unaffected. New playback streams join
  after a metadata poll; ended streams disappear without ending the meeting.
- While Discord has an uncorked microphone recording stream, the microphone
  track is silent. Local speech cannot be attributed to a destination app.
  Other meetings' output still records, but simultaneous local speech is lost.
- Both tracks use a bounded 600 ms lookahead, exceeding the 500 ms metadata
  freshness limit, so the microphone policy can discard onset audio. Startup
  contains silence, and stopping loses up to 600 ms of buffered trailing audio.
  This is a privacy tradeoff, not clock synchronisation or lossless capture.
- Metadata errors or staleness produce silence, never mixed-source fallback.
  Unknown output applications without an identifiable executable are silent.
  This can suppress a legitimate application with incomplete metadata.

## Limits

Generic browser WebRTC metadata does not identify a website. Discord hidden
behind generic metadata cannot be distinguished from Meet or Teams and is not
guaranteed excluded. This policy also cannot remove Discord played acoustically
through speakers and picked up by the microphone, or audio rebroadcast by another
application or a hardware loopback input. Use headphones and a microphone input
without hardware loopback. It does not inspect content, window titles or speech.
A changed launcher, an absolute `/usr/bin/parec` invocation or another capture
backend bypasses this local adapter and requires revalidation.

The currently installed desktop was closed during installation. Protection applies
on its next normal launch. Its binary and launcher hashes were preserved.

## Verification

Run policy/installer tests:

```
python3 -m unittest discover -s tools/linux -p 'test_*.py' -v
```

Run acceptance against the **installed** private command directory:

```
python3 tools/linux/validate_discord_privacy.py <launcher>/host-bin <evidence>/output
python3 tools/linux/validate_privacy_microphone.py <launcher>/host-bin <evidence>/microphone
```

The first acceptance creates an inaudible temporary null sink containing Teams
(440 Hz), Discord desktop (880 Hz), and identifiable Discord browser (1320 Hz).
It proves all tones exist in an unfiltered control and only Teams remains through
the actual installed adapter; it also tests the detector's exact metadata command.
The second uses a remapped synthetic source instead of a physical microphone,
proving audio is present, suppressed during simulated Discord microphone use,
and resumes. Neither test uses real conversation audio or the meeting library.
Temporary audio modules and child processes are stopped in `finally` blocks.

Evidence for the 2026-11-23 installation is under
`target/discord-privacy-validation/`. No frontend or Rust code changed, so no
native build or frontend suite was repeated.
