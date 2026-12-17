package app.coxinha.recorder

import android.content.Context
import android.content.pm.PackageManager
import android.net.Network
import android.net.Uri
import org.json.JSONObject
import java.security.MessageDigest
import java.security.SecureRandom
import java.util.Base64

internal fun Pairing.account() = JSONObject().put("provider", provider)
    .put("client", client).put("folder", folder).put("key", key)

internal fun Context.openRelay(account: JSONObject, network: Network, active: () -> Boolean,
                              rotate: (JSONObject) -> Unit): Relay {
    val pair = Pairing(account.optString("provider", MICROSOFT), account.getString("client"),
        account.getString("folder"), account.getString("key"))
    return when (pair.provider) {
        GOOGLE -> GoogleDrive(driveToken(account.getString("email")), network, active).apply { verify(pair) }
        DAV -> WebDav(pair, account.getString("user"), account.getString("password"), network, active)
            .apply { verify() }
        MICROSOFT -> OneDrive(network, active).apply {
            val auth = refresh(pair.client, account.getString("refresh"))
            if (auth.has("refresh_token")) rotate(account.put("refresh", auth.getString("refresh_token")))
            open(auth.getString("access_token"), pair.folder)
        }
        else -> error("Unknown provider")
    }
}

internal class MicrosoftLogin(context: Context, private val pair: Pairing) {
    private val state = encode(ByteArray(32).also(SecureRandom()::nextBytes))
    private val verifier = encode(ByteArray(48).also(SecureRandom()::nextBytes))
    private val deadline = android.os.SystemClock.elapsedRealtime() + 180000L
    @Suppress("DEPRECATION")
    private val signature = context.packageManager.getPackageInfo(context.packageName,
        PackageManager.GET_SIGNING_CERTIFICATES).signingInfo!!.apkContentsSigners.single().toByteArray()
    // Entra identifies the installed Android client by the signing certificate fingerprint.
    private val hash = Base64.getEncoder().encodeToString(MessageDigest.getInstance("SHA-1").digest(signature))
    private val redirect = "msauth://" + context.packageName + "/" + Uri.encode(hash)
    val url: Uri = Uri.parse("$AUTH/authorize").buildUpon()
        .appendQueryParameter("client_id", pair.client).appendQueryParameter("response_type", "code")
        .appendQueryParameter("redirect_uri", redirect).appendQueryParameter("scope", SCOPE)
        .appendQueryParameter("prompt", "select_account").appendQueryParameter("state", state)
        .appendQueryParameter("code_challenge", fingerprint(verifier))
        .appendQueryParameter("code_challenge_method", "S256").build()

    fun complete(uri: Uri): JSONObject {
        val expected = Uri.parse(redirect)
        check(android.os.SystemClock.elapsedRealtime() <= deadline && uri.scheme == expected.scheme &&
            uri.authority == expected.authority && uri.path == expected.path && uri.fragment == null)
        check(uri.getQueryParameters("state").single() == state && uri.getQueryParameter("error") == null)
        val drive = OneDrive()
        val auth = drive.exchange(pair.client, uri.getQueryParameters("code").single(), redirect, verifier)
        drive.open(auth.getString("access_token"), pair.folder)
        return pair.account().put("refresh", auth.getString("refresh_token"))
    }
}
