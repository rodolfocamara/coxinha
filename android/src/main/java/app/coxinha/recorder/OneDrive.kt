package app.coxinha.recorder

import android.net.Network
import org.json.JSONObject
import java.io.IOException
import java.net.URL
import java.net.URLEncoder
import java.security.MessageDigest
import javax.net.ssl.HttpsURLConnection

private const val AUTH = "https://login.microsoftonline.com/common/oauth2/v2.0"
private const val DRIVE = "https://graph.microsoft.com/v1.0/me/drive"
private const val SCOPE = "offline_access https://graph.microsoft.com/Files.ReadWrite.AppFolder"

internal class OneDrive(private val network: Network? = null, private val active: () -> Boolean = { true }) : Relay {
    private var token: String? = null
    private lateinit var root: String

    private fun request(
        url: String, method: String = "GET", body: ByteArray? = null, length: Int = body?.size ?: 0,
        type: String = "application/json", range: String? = null, allowMissing: Boolean = false
    ): JSONObject {
        check(active())
        val endpoint = URL(url)
        require(endpoint.protocol == "https")
        val connection = (network?.openConnection(endpoint) ?: endpoint.openConnection()) as HttpsURLConnection
        try {
            connection.requestMethod = method
            connection.instanceFollowRedirects = false
            connection.connectTimeout = 15000
            connection.readTimeout = 45000
            if (url.startsWith("$DRIVE/")) connection.setRequestProperty("Authorization", "Bearer ${checkNotNull(token)}")
            if (body != null) {
                connection.doOutput = true
                connection.setFixedLengthStreamingMode(length)
                connection.setRequestProperty("Content-Type", type)
                range?.let { connection.setRequestProperty("Content-Range", it) }
                connection.outputStream.use { it.write(body, 0, length) }
            }
            val status = connection.responseCode
            if (allowMissing && status in listOf(404, 410)) return JSONObject().put("missing", true)
            val stream = when {
                status in 200..299 -> connection.inputStream
                url.startsWith("$AUTH/") && status == 400 -> connection.errorStream
                else -> throw IOException("Request failed ($status)")
            }
            return stream.bufferedReader().use { JSONObject(it.readText()) }
        } finally {
            connection.disconnect()
        }
    }

    private fun authorize(path: String, vararg fields: Pair<String, String>): JSONObject {
        val body = fields.joinToString("&") { (k, v) -> "$k=${URLEncoder.encode(v, "UTF-8")}" }
        return request("$AUTH/$path", "POST", body.toByteArray(), type = "application/x-www-form-urlencoded")
    }

    fun begin(client: String) = authorize("devicecode", "client_id" to client, "scope" to SCOPE)

    fun poll(client: String, code: String) = authorize("token", "client_id" to client,
        "grant_type" to "urn:ietf:params:oauth:grant-type:device_code", "device_code" to code)

    fun refresh(client: String, refresh: String) = authorize("token", "client_id" to client,
        "grant_type" to "refresh_token", "refresh_token" to refresh, "scope" to SCOPE)

    fun open(access: String, expected: String) {
        token = access
        val id = request("$DRIVE/special/approot").getString("id")
        check(encode(MessageDigest.getInstance("SHA-256").digest(id.toByteArray())) == expected)
        root = "$DRIVE/items/${android.net.Uri.encode(id)}"
    }

    override fun create(name: String): String {
        val body = JSONObject().put("item", JSONObject().put("@microsoft.graph.conflictBehavior", "replace"))
        return request("$root:/$name.cxr:/createUploadSession", "POST", body.toString().toByteArray())
            .getString("uploadUrl")
    }

    override fun received(name: String, key: ByteArray): Boolean {
        val item = request("$root:/$name.ack", allowMissing = true)
        if (item.optBoolean("missing")) return false
        check(item.getLong("size") in 1..256)
        val receipt = request(item.getString("@microsoft.graph.downloadUrl"))
        return MessageDigest.isEqual(decode(receipt.getString("mac")), sign(key, "received/$name"))
    }

    override fun session(url: String): UploadSession = object : UploadSession {
        private fun next(value: JSONObject) =
            value.getJSONArray("nextExpectedRanges").getString(0).substringBefore('-').toLong()

        override fun offset(): Long? {
            val value = request(url, allowMissing = true)
            return if (value.optBoolean("missing")) null else next(value)
        }

        override fun send(offset: Long, bytes: ByteArray, length: Int, total: Long): Long {
            val value = request(url, "PUT", bytes, length, "application/octet-stream",
                "bytes $offset-${offset + length - 1}/$total")
            if (value.has("nextExpectedRanges")) return next(value)
            check(value.getLong("size") == total && value.has("id"))
            return total
        }
    }
}
