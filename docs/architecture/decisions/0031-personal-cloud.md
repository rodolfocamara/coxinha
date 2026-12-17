# 0031 Personal storage without an account service

A separate public OAuth registration serves the signed recorder and desktop.
Ship only public IDs. Keep authorization and credential storage local to each
device. A build may supply defaults. Self-builds also accept overrides in
Settings. Production Google and Android registrations must belong to the same
Cloud project. No client secrets or access grants belong in source control.

Use delegated OneDrive AppFolder or Drive appDataFolder. For WebDAV, users
select an existing HTTPS collection and supply an app password on each device.
A WebDAV account may grant broader access. Prefer a dedicated account.
The desktop opens an ephemeral loopback callback only during explicit browser
sign-in, with state validation, PKCE and a deadline. No LAN listener is needed.

Retain the encrypted format and private pairing key from ADR 0030. Bind Drive
and WebDAV pairings to an inbox marker as well as the selected provider.
Upload order, receipt semantics, manual export and on-device retention remain
independent of storage. The cloud learns activity, sizes and object names.
Account sign-out stops local delivery. It does not delete cloud data.
