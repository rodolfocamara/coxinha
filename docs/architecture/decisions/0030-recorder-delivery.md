# 0030 Opt-in encrypted recorder delivery

[ADR 0031](0031-personal-cloud.md) supersedes the provider and sign-in choices.

Keep capture, UI and persistent jobs native to Android. Use the desktop Rust
actor for import and the existing backlog. No mobile Rust runtime or always-on
server. Use a separate public client, device authorization and delegated
Files.ReadWrite.AppFolder access. The operator supplies a registration.
The two clients authenticate independently. Store refresh credentials using
Android Keystore and the desktop credential store. Exchange the pairing key
outside OneDrive. A folder fingerprint prevents accidental account mismatch.

Upload a private encrypted snapshot via a resumable Graph session. CXR1
encodes the existing CX01 WAV in independently authenticated blocks. Each
snapshot has a fresh random object name. Derive an AES-256-GCM key with
HMAC-SHA256 over the domain and object name. Bind the file length and block
position. Use a separate HMAC domain for desktop receipts. A receipt is
specific to that snapshot. A cloud listing cannot forge confirmation.
The provider sees sizes, timing, random names and account metadata. Anyone
holding the pairing secret and files can decrypt them. Keep the pairing
secret private. USB remains an explicit plaintext export.

Preserve originals even after receipt. No cloud cleanup, other providers
or automatic removal in this version. Disconnecting is local to each device.
