# 0147 Personal cloud delivery

Let the maintainer configure public client IDs once. Anyone can then use their
own storage without a Coxinha account. Keep offline capture and manual USB as
the default. A fork can override registrations. Do not reuse calendar grants.

## Acceptance

- In desktop Integrations choose OneDrive, Google Drive or an existing HTTPS
  WebDAV collection. Show registration fields only for missing defaults or
  an explicit override. Merely opening Settings makes no cloud requests.
- Use browser authorization with PKCE and a short-lived loopback callback
  on desktop. Use a registered redirect and PKCE on Android for Microsoft,
  and Google Play services authorization for Drive. Never send a refresh
  token, provider password or desktop configuration secret in a QR code.
- Scan a private code locally or paste it. Verify that the phone can access
  the paired storage before enabling delivery. Reject another account,
  project or collection. Retain earlier OneDrive credentials and codes.
- Upload only encrypted CXR1 snapshots to the provider. Resume interrupted
  uploads. Keep the original after transfer. Authenticate acknowledgements.
  The desktop imports the same meeting and notes at most once across retries.
  A disconnected or cancelled account cannot enable a later connection.
- Cover provider selection, registration overrides, callback validation,
  pairing, chunk boundaries, interrupted delivery and import with synthetic
  tests. Live consent and quota checks require registered test clients.
