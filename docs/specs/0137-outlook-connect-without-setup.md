# 0137 — Connecting Outlook needs no setup

Status: in-progress
Phase: F1
Date: 2026-12-05

## Why

Connecting Outlook asked for an Application (client) ID and a tenant. The
values came from the browser profile or from a `.env.local` that only the
owner's machine has. After a reinstall on 2026-12-05 the profile was empty
and the build had no `.env.local`, so Settings showed the fields again and
Connect stayed disabled. A user should click Connect, sign in in the browser
that opens, and be done.

The client ID of a public client using PKCE is not a secret (Microsoft
identity platform, public client applications), so it can ship in the binary.

## Non-goals

- Personal Microsoft accounts (Outlook.com). The registration accepts work
  and school accounts only.
- Publisher verification. Until the registration has a verified publisher,
  users in other organizations cannot consent themselves; an administrator
  there has to approve Coxinha.
- Moving the client ID to the Rust side. `calendar_begin` keeps validating
  whatever the frontend sends.

## Design

- On 2026-12-05 the registration "Coxinha Desktop (calendar)" changed from
  single-tenant (`AzureADMyOrg`, ituran.com.br) to multi-tenant
  (`AzureADMultipleOrgs`), so the built-in tenant is `organizations`.
- `src/features/agenda/outlookApp.ts` holds the built-in client ID and tenant.
  `VITE_OUTLOOK_CLIENT_ID` and `VITE_OUTLOOK_TENANT` at build time override
  them; an empty variable does not.
- Precedence for each value: a value saved in `localStorage`
  (`outlook.clientId`, `outlook.tenant`) from an earlier version or from the
  advanced settings, then the build override, then the built-in value.
- Connect saves a value in `localStorage` only when it differs from the
  default, and removes the key otherwise, so a later change of the default
  reaches users who never customised it. A blank field means the default.
- Settings › Integrations shows only the explanation and Connect (or
  Reconnect). Client ID and tenant sit in a collapsed "Use another Microsoft
  app registration" section whose fields render only once it is opened.
  Connect is never disabled for a missing client ID.
- Sign-in errors say what happened and what to do: cancelled in the browser,
  not finished within three minutes, refused by Microsoft, Microsoft
  temporarily unavailable (`server_error`, `temporarily_unavailable` from the
  authorize redirect), an invalid custom client ID or tenant.

## Acceptance

1. A build without `VITE_OUTLOOK_*` uses the built-in client ID and tenant.
   (unit: `outlookApp.test.ts`; UI: Connect calls `calendar.begin` with them)
2. A client ID and tenant saved in `localStorage` by an earlier version are
   still used. (UI)
3. The default flow shows no client ID or tenant field, and Connect is
   enabled. (UI)
4. Connect with the default values leaves no `outlook.*` key in
   `localStorage`; a custom value is kept. (UI)
5. `server_error` and `temporarily_unavailable` on the redirect map to
   `calendar.providerUnavailable` and end the wait. (unit, Rust)
6. Live sign-in with the built-in values on Linux and Windows. (manual)
