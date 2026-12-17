package app.coxinha.recorder

import org.json.JSONObject

// Exercise the provider-specific HTTP contracts without signing in or opening a socket.
internal fun exerciseCloudAdapters() {
    val key = ByteArray(32)
    val pair = Pairing(GOOGLE, "", fingerprint("google/synthetic"), encode(key))
    val uploadUrl = "https://www.googleapis.com/upload/drive/v3/files?uploadType=resumable"
    val drive = GoogleDrive(object : Transport {
        override fun request(url: String, method: String, data: ByteArray?, length: Int,
                             headers: Map<String, String>): Response {
            fun json(body: JSONObject) = Response(200, body.toString().toByteArray(), null, null)
            return when {
                url.contains("about?") -> json(JSONObject().put("user", JSONObject()
                    .put("permissionId", "synthetic").put("emailAddress", "test@example.test")))
                url.contains("spaces=appDataFolder") -> {
                    check(url.contains(pair.marker))
                    json(JSONObject("""{"files":[{"id":"link"}]}"""))
                }
                url.endsWith("link?alt=media") -> json(JSONObject().put("folder", pair.folder))
                url == uploadUrl && method == "POST" -> {
                    check(JSONObject(String(checkNotNull(data))).getJSONArray("parents").getString(0) == "appDataFolder")
                    Response(200, byteArrayOf(), uploadUrl, null)
                }
                url == uploadUrl && method == "PUT" -> {
                    if (length == 0) {
                        check(headers["Content-Range"] == "bytes */100")
                        Response(308, byteArrayOf(), null, "bytes=0-39")
                    } else {
                        check(headers["Content-Range"] == "bytes 40-99/100")
                        json(JSONObject().put("id", "saved"))
                    }
                }
                else -> error("Unexpected request")
            }
        }
    })
    check(drive.verify(pair) == "test@example.test")
    check(runCatching { drive.verify(Pairing(GOOGLE, "", fingerprint("other"), pair.key)) }.isFailure)
    val upload = drive.session(drive.create("fixture"))
    check(upload.offset(100) == 40L)
    check(upload.send(40, ByteArray(60), 60, 100) == 100L)

    val root = "https://cloud.example.test/test/"
    val davPair = Pairing(DAV, root, fingerprint("webdav/$root"), encode(key))
    val files = mutableMapOf(davPair.marker to JSONObject().put("folder", davPair.folder).toString().toByteArray())
    val dav = WebDav(davPair, object : Transport {
        override fun request(url: String, method: String, data: ByteArray?, length: Int,
                             headers: Map<String, String>): Response {
            check(url.startsWith(root))
            val path = url.removePrefix(root)
            if (method == "PUT") files[path] = checkNotNull(data).copyOf(length)
            return Response(if (path in files) 200 else 404, files[path] ?: byteArrayOf(), null, null,
                files[path]?.size?.toLong() ?: -1)
        }
    })
    dav.verify()
    val total = FRAGMENT + 10L
    val first = dav.session(dav.create("fixture"))
    check(first.offset(total) == 0L)
    files["fixture.0.part"] = ByteArray(3)
    check(first.offset(total) == 0L)
    first.send(0, ByteArray(FRAGMENT), FRAGMENT, total)
    check("fixture.cxr" !in files)
    val resumed = dav.session("fixture")
    check(resumed.offset(total) == FRAGMENT.toLong())
    resumed.send(FRAGMENT.toLong(), ByteArray(10), 10, total)
    check(JSONObject(String(files.getValue("fixture.cxr"))).getLong("size") == total)
    check(!dav.received("fixture", key))
    files["fixture.ack"] = JSONObject().put("mac", encode(sign(key, "received/fixture"))).toString().toByteArray()
    check(dav.received("fixture", key))
    check(!dav.received("fixture", ByteArray(32) { 1 }))
}
