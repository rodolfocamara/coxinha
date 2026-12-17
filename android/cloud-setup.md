# Register personal storage for a build

The maintainer registers the app once per distribution. Each user authorizes
their own storage separately on desktop and phone. No Coxinha service holds
user credentials. Offline recording, USB export and WebDAV need no OAuth
registration. Keep development and production registrations separate.

## Microsoft

1. In [App registrations](https://entra.microsoft.com/#view/Microsoft_AAD_RegisteredApps/ApplicationsListBlade)
   register a dedicated application for organizational directories and
   personal Microsoft accounts. Use a separate registration from calendars.
2. Under Authentication add **Mobile and desktop applications** with
   `http://localhost/callback`. The browser returns to a temporary local port.
   [Microsoft ignores the port for localhost](https://learn.microsoft.com/en-us/entra/identity-platform/reply-url).
3. Add the **Android** platform with package `app.coxinha.recorder` and
   the Base64 SHA-1 signature hash of the installed signing certificate.
   Keep the [generated redirect](https://learn.microsoft.com/en-us/entra/identity-platform/scenario-mobile-app-configuration).
   Both apps use the authorization code flow with PKCE.
4. Select delegated Microsoft Graph permissions
   [Files.ReadWrite.AppFolder](https://learn.microsoft.com/en-us/graph/onedrive-sharepoint-appfolder)
   and `offline_access`. Remove unrelated default permissions. No application
   permissions, client secret, implicit grant or device flow are needed.
   Use the **Application (client) ID** as the Microsoft desktop setting.
5. Test a resumable upload against a disposable account before distribution.
   The [upload session reference](https://learn.microsoft.com/en-us/graph/api/driveitem-createuploadsession)
   lists broader permissions than the app folder guide. Check for tenant
   restrictions or denial before considering any permission change.
   Review [publisher verification](https://learn.microsoft.com/en-us/entra/identity-platform/publisher-verification-overview)
   before inviting organizational users.

## Google

1. Create a project and enable the [Google Drive API](https://console.cloud.google.com/apis/library/drive.googleapis.com).
   In [Google Auth Platform](https://console.cloud.google.com/auth/overview)
   enter branding and contact information. Set Audience to External, keep
   Testing and add the accounts that will test both devices.
2. In Data Access request only
   [drive.appdata](https://developers.google.com/workspace/drive/api/guides/appdata)
   (`https://www.googleapis.com/auth/drive.appdata`). This non-sensitive
   scope uses hidden application storage.
3. Create two [clients](https://console.cloud.google.com/auth/clients)
   **in the same project**. Use **Desktop app** for desktop and **Android**
   for package `app.coxinha.recorder` with the SHA-1 certificate fingerprint
   in colon-separated hex. Google Play services identifies the installed app.
   Only the desktop client ID goes in desktop settings.
4. Testing refresh grants [expire after seven days](https://developers.google.com/identity/protocols/oauth2#expiration)
   with this scope. Before general distribution set up the public consent
   screen, support and privacy links, complete any required verification
   and publish the production audience. Register each distributed signing
   certificate, including the Play app signing certificate when applicable.

## Signing and configuration

Use the certificate of the installed APK. For store distribution the upload
certificate may differ. Keep the signing key private.

```sh
apksigner verify --print-certs "$APK"
# Use the signer certificate SHA-1 hex digest from the output.
printf '%s' "$SHA1_HEX" | xxd -r -p | openssl base64 -A
printf '%s' "$SHA1_HEX" | sed 's/../&:/g;s/:$//' | tr a-f A-F
```

The first conversion is for Microsoft and the second for Google. Supply
public identifiers to the desktop frontend build with
`VITE_RECORDER_MICROSOFT_CLIENT_ID` and `VITE_RECORDER_GOOGLE_CLIENT_ID`.
Users can override these under Settings › Integrations › Phone recordings.
A Google override requires a matching Android registration for that project.
Never put secrets, tokens, pairing text or credential files into the bundle,
repository, issue tracker or build logs. Google documents the installed
[client secret parameter](https://developers.google.com/identity/protocols/oauth2/native-app)
as optional. For a local build that requires it, the desktop process accepts
`COXINHA_DRIVE_CLIENT_SECRET` only with a matching `COXINHA_DRIVE_CLIENT_ID`
at runtime. Keep both out of frontend configuration.

For WebDAV create a dedicated collection under an existing HTTPS server
with PROPFIND, HEAD, GET and PUT support. Use its direct URL without
redirects and a separate [app password](https://docs.nextcloud.com/server/latest/user_manual/en/files/access_webdav.html)
on each device. Files appear as encrypted parts followed by a size manifest.

Follow the [pairing and smoke test](README.md#optional-personal-cloud-delivery)
with synthetic audio. Check offline capture, interruption, retry, a single
import with notes, authenticated receipt, wrong-account rejection and
disconnect on each device. Verify the requested grants before release.
