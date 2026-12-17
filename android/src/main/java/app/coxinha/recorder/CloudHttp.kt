package app.coxinha.recorder

import android.net.Network
import org.json.JSONObject
import java.io.IOException
import java.net.URL
import javax.net.ssl.HttpsURLConnection

internal class Response(val status: Int, val body: ByteArray, val location: String?, val range: String?,
                        val contentLength: Long = -1) {
    fun json(): JSONObject {
        check(status in 200..299)
        return JSONObject(String(body))
    }
}

internal interface Transport {
    fun request(url: String, method: String = "GET", data: ByteArray? = null, length: Int = data?.size ?: 0,
                headers: Map<String, String> = emptyMap()): Response
}

internal class CloudHttp(
    private val network: Network?, private val active: () -> Boolean,
    private val prefix: String, private val authorization: String
) : Transport {
    override fun request(url: String, method: String, data: ByteArray?, length: Int,
                         headers: Map<String, String>): Response {
        check(active() && prefix.endsWith('/') && url.startsWith(prefix))
        val endpoint = URL(url)
        require(endpoint.protocol == "https" && endpoint.userInfo == null)
        val c = (network?.openConnection(endpoint) ?: endpoint.openConnection()) as HttpsURLConnection
        try {
            c.requestMethod = method
            c.instanceFollowRedirects = false
            c.connectTimeout = 15000
            c.readTimeout = 45000
            c.setRequestProperty("Authorization", authorization)
            headers.forEach { (key, value) -> c.setRequestProperty(key, value) }
            if (data != null) {
                c.doOutput = true
                c.setFixedLengthStreamingMode(length)
                c.outputStream.use { it.write(data, 0, length) }
            }
            val status = c.responseCode
            if (status !in 200..299 && status !in listOf(308, 404, 410)) throw IOException("Cloud request failed ($status)")
            val bytes = if (method == "HEAD" || status !in 200..299) byteArrayOf() else
                c.inputStream.use { input ->
                    val buffer = ByteArray(65537)
                    var count = 0
                    while (count < buffer.size) {
                        val n = input.read(buffer, count, buffer.size - count)
                        if (n == -1) break
                        count += n
                    }
                    buffer.copyOf(count)
                }
            check(bytes.size <= 65536)
            return Response(status, bytes, c.getHeaderField("Location"), c.getHeaderField("Range"), c.contentLengthLong)
        } finally {
            c.disconnect()
        }
    }
}
