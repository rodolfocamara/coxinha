package app.coxinha.recorder

import java.net.URI
import java.security.MessageDigest
import java.util.UUID

internal const val MICROSOFT = "onedrive"
internal const val GOOGLE = "google"
internal const val DAV = "webdav"
internal fun fingerprint(value: String) = encode(MessageDigest.getInstance("SHA-256").digest(value.toByteArray()))

internal class Pairing(val provider: String, val client: String, val folder: String, val key: String) {
    val marker get() = encode(sign(decode(key), "received/pair")) + ".link"
}

internal fun parsePairing(text: String): Pairing {
    require(text.length in 1..2048)
    val p = text.split('.')
    require(p.size in 4..5)
    val folder = p[p.size - 2]
    val key = p.last()
    for (part in listOf(folder, key)) require(decode(part).size == 32 && encode(decode(part)) == part)
    return when {
        p.size == 4 && p[0] == "CX1" -> {
            require(UUID.fromString(p[1]).toString() == p[1])
            Pairing(MICROSOFT, p[1], folder, key)
        }
        p.size == 4 && p[0] == "CX2" && p[1] == GOOGLE -> Pairing(GOOGLE, "", folder, key)
        p.size == 5 && p[0] == "CX2" && p[1] == DAV -> {
            val url = String(decode(p[2]))
            val uri = URI(url)
            require(uri.scheme == "https" && uri.host != null && uri.userInfo == null &&
                uri.fragment == null && uri.query == null && uri.path.trim('/').isNotEmpty() &&
                url.endsWith('/') && fingerprint("webdav/$url") == folder)
            Pairing(DAV, url, folder, key)
        }
        else -> throw IllegalArgumentException()
    }
}

internal fun driveOffset(range: String?): Long {
    if (range == null) return 0
    val last = requireNotNull(Regex("bytes=0-([0-9]+)").matchEntire(range)).groupValues[1].toLong()
    return Math.addExact(last, 1L)
}
