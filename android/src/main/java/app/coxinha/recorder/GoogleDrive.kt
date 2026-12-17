package app.coxinha.recorder

import android.accounts.Account
import android.content.Context
import android.net.Network
import android.net.Uri
import com.google.android.gms.auth.api.identity.AuthorizationRequest
import com.google.android.gms.auth.api.identity.Identity
import com.google.android.gms.common.api.Scope
import com.google.android.gms.tasks.Tasks
import org.json.JSONArray
import org.json.JSONObject
import java.security.MessageDigest
import java.util.concurrent.TimeUnit

private const val ROOT = "https://www.googleapis.com/"
private const val API = ROOT + "drive/v3/"
private const val UPLOAD = ROOT + "upload/drive/v3/files"
internal const val GOOGLE_FRAGMENT = 12 * 256 * 1024

internal fun driveAccess(email: String? = null): AuthorizationRequest {
    val builder = AuthorizationRequest.builder().setRequestedScopes(
        listOf(Scope("https://www.googleapis.com/auth/drive.appdata"))
    ).setOptOutIncludingGrantedScopes(true)
    if (email == null) builder.setPrompt(AuthorizationRequest.Prompt.SELECT_ACCOUNT)
    else builder.setAccount(Account(email, "com.google"))
    return builder.build()
}

internal fun Context.driveToken(email: String): String = checkNotNull(Tasks.await(
    Identity.getAuthorizationClient(this).authorize(driveAccess(email)), 45, TimeUnit.SECONDS
).accessToken)

internal class GoogleDrive(private val http: Transport) : Relay {
    constructor(token: String, network: Network? = null, active: () -> Boolean = { true }) :
        this(CloudHttp(network, active, ROOT, "Bearer $token"))

    fun verify(pair: Pairing): String {
        val user = http.request(API + "about?fields=user(permissionId,emailAddress)").json().getJSONObject("user")
        check(fingerprint("google/" + user.getString("permissionId")) == pair.folder)
        check(read(pair.marker)?.getString("folder") == pair.folder)
        return user.getString("emailAddress")
    }

    private fun read(name: String): JSONObject? {
        val q = Uri.encode("name = '$name' and trashed = false")
        val files = http.request(API + "files?spaces=appDataFolder&q=$q&fields=files(id)").json().getJSONArray("files")
        if (files.length() == 0) return null
        val id = Uri.encode(files.getJSONObject(0).getString("id"))
        return http.request(API + "files/$id?alt=media").json()
    }

    override fun received(name: String, key: ByteArray): Boolean {
        val receipt = read("$name.ack") ?: return false
        return MessageDigest.isEqual(decode(receipt.getString("mac")), sign(key, "received/$name"))
    }

    override fun create(name: String): String {
        val meta = JSONObject().put("name", "$name.cxr").put("parents", JSONArray().put("appDataFolder"))
        val response = http.request("$UPLOAD?uploadType=resumable", "POST", meta.toString().toByteArray(),
            headers = mapOf("Content-Type" to "application/json; charset=UTF-8",
                "X-Upload-Content-Type" to "application/octet-stream"))
        check(response.status in 200..299)
        return checkNotNull(response.location)
    }

    override fun session(url: String) = object : UploadSession {
        override val fragment = GOOGLE_FRAGMENT
        private fun part(range: String, bytes: ByteArray, length: Int): Long? {
            check(url.startsWith("$UPLOAD?"))
            val response = http.request(url, "PUT", bytes, length,
                mapOf("Content-Range" to range, "Content-Type" to "application/octet-stream"))
            return when (response.status) {
                308 -> driveOffset(response.range)
                404, 410 -> null
                else -> {
                    check(response.json().has("id"))
                    totalSize
                }
            }
        }
        private var totalSize = 0L
        override fun offset(total: Long): Long? {
            totalSize = total
            return part("bytes */$total", byteArrayOf(), 0)
        }
        override fun send(offset: Long, bytes: ByteArray, length: Int, total: Long) =
            checkNotNull(part("bytes $offset-" + (offset + length - 1) + "/$total", bytes, length))
    }
}
