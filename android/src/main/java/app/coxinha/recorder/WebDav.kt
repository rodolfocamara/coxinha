package app.coxinha.recorder

import android.net.Network
import org.json.JSONObject
import java.security.MessageDigest
import java.util.Base64

internal class WebDav(private val pair: Pairing, private val http: Transport) : Relay {
    constructor(pair: Pairing, user: String, password: String, network: Network? = null,
                active: () -> Boolean = { true }) : this(pair, CloudHttp(network, active,
        pair.client, "Basic " + Base64.getEncoder().encodeToString("$user:$password".toByteArray())))

    private val root = pair.client

    fun verify() {
        check(http.request(root + pair.marker).json().getString("folder") == pair.folder)
    }

    override fun received(name: String, key: ByteArray): Boolean {
        val result = http.request("$root$name.ack")
        if (result.status == 404) return false
        return MessageDigest.isEqual(decode(result.json().getString("mac")), sign(key, "received/$name"))
    }

    override fun create(name: String) = name

    override fun session(url: String) = object : UploadSession {
        private fun part(offset: Long) = "$root$url." + offset / fragment + ".part"
        private fun finish(total: Long) {
            val data = JSONObject().put("size", total).toString().toByteArray()
            check(http.request("$root$url.cxr", "PUT", data).status in 200..299)
        }
        override fun offset(total: Long): Long {
            var start = 0L
            while (start < total) {
                val response = http.request(part(start), "HEAD")
                if (response.status == 404) return start
                check(response.status in 200..299)
                if (response.contentLength != minOf(total - start, fragment.toLong())) return start
                start += fragment
            }
            finish(total)
            return total
        }
        override fun send(offset: Long, bytes: ByteArray, length: Int, total: Long): Long {
            check(http.request(part(offset), "PUT", bytes, length,
                mapOf("Content-Type" to "application/octet-stream")).status in 200..299)
            val next = offset + length
            if (next == total) finish(total)
            return next
        }
    }
}
