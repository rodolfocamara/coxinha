package app.coxinha.recorder

import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class CloudTest {
    @get:Rule val folder = TemporaryFolder()
    private val key = encode(ByteArray(32) { it.toByte() })
    private val digest = fingerprint("fixture")

    @Test fun legacyAndDrivePairingAreDistinct() {
        val legacy = "CX1.00000000-0000-4000-8000-000000000001.$digest.$key"
        assertEquals(MICROSOFT, parsePairing(legacy).provider)
        val google = parsePairing("CX2.google.$digest.$key")
        assertEquals(GOOGLE, google.provider)
        assertEquals(encode(sign(decode(key), "received/pair")) + ".link", google.marker)
        for (bad in listOf("CX2.other.$digest.$key", "CX2.google.$digest.", "$legacy.extra", "CX1.invalid.$digest.$key")) {
            assertThrows(IllegalArgumentException::class.java) { parsePairing(bad) }
        }
    }

    @Test fun davRequiresThePairedHttpsCollection() {
        fun code(url: String, target: String = url) =
            "CX2.webdav." + encode(url.toByteArray()) + "." + fingerprint("webdav/$target") + ".$key"
        val good = "https://cloud.example.test/app/"
        assertEquals(good, parsePairing(code(good)).client)
        for (value in listOf(code(good, "other"), code(good.replace("https", "http")),
            code(good + "?query/"), code("https://user@cloud.example.test/files/"))) {
            assertThrows(IllegalArgumentException::class.java) { parsePairing(value) }
        }
    }

    @Test fun googleResumesAtTheAcknowledgedByteAndAcceptsACompletedSession() {
        assertEquals(0L, driveOffset(null))
        assertEquals(43L, driveOffset("bytes=0-42"))
        assertThrows(IllegalArgumentException::class.java) { driveOffset("bytes=3-42") }
        val file = folder.newFile()
        file.writeBytes(ByteArray(GOOGLE_FRAGMENT + 100) { it.toByte() })
        var accepted = 42L
        var calls = 0
        val session = object : UploadSession {
            override val fragment = GOOGLE_FRAGMENT
            override fun offset(total: Long) = accepted
            override fun send(offset: Long, bytes: ByteArray, length: Int, total: Long): Long {
                assertEquals(accepted, offset)
                if (offset + length != total) assertEquals(0, length % (256 * 1024))
                assertEquals(offset.toByte(), bytes.first())
                accepted += if (calls == 0) 13 else length
                calls++
                return accepted
            }
        }
        repeat(2) { assertTrue(upload(file, session) {}) }
        assertEquals(file.length(), accepted)
        assertEquals(3, calls)
        accepted = 0
        assertThrows(IllegalStateException::class.java) {
            upload(file, object : UploadSession by session {
                override fun send(offset: Long, bytes: ByteArray, length: Int, total: Long) = offset
            }) {}
        }
    }
}
