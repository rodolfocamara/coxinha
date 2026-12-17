package app.coxinha.recorder

import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.IOException

class DeliveryTest {
    @get:Rule val folder = TemporaryFolder()

    private val key = ByteArray(32) { it.toByte() }
    private val name = "00000000-0000-4000-8000-000000000002"
    private val metadata = """{"id":"00000000-0000-4000-8000-000000000001","title":"Synthetic","started":1600000000}""".toByteArray()

    @Test fun compatibleWithRust() {
        val clip = Recording.create(folder.root, "Synthetic")
        clip.pcm.writeBytes(byteArrayOf(1, 2, 3, 4))
        val output = ByteArrayOutputStream()
        clip.seal(metadata, output, key, name)
        val value = encode(output.toByteArray()) + "\n" + encode(sign(key, "received/$name")) + "\n"
        val fixture = File("src/test/resources/delivery.txt")
        assertEquals(fixture.readText(), value)
        assertFalse(String(output.toByteArray()).contains("Synthetic"))
    }

    @Test fun resumeFromServerRangeWithOriginalIntact() {
        val clip = Recording.create(folder.root, "Synthetic")
        val samples = ByteArray(FRAGMENT * 2) { (it % 79).toByte() }
        clip.pcm.writeBytes(samples)
        val file = folder.newFile()
        file.outputStream().use { clip.seal(metadata, it, key, name) }
        val remote = ByteArrayOutputStream()
        val session = object : UploadSession {
            var fail = true
            override fun offset(total: Long) = remote.size().toLong()
            override fun send(offset: Long, bytes: ByteArray, length: Int, total: Long): Long {
                assertEquals(offset, this.offset(total))
                if (offset == FRAGMENT.toLong() && fail) throw IOException()
                if (offset + length < total) assertEquals(0, length % (320 * 1024))
                remote.write(bytes, 0, length)
                return this.offset(total)
            }
        }
        assertThrows(IOException::class.java) { upload(file, session) {} }
        assertEquals(FRAGMENT, remote.size())
        session.fail = false
        assertTrue(upload(file, session) {})
        assertArrayEquals(file.readBytes(), remote.toByteArray())
        assertArrayEquals(samples, clip.pcm.readBytes())
        assertFalse(upload(file, object : UploadSession by session {
            override fun offset(total: Long): Long? = null
        }) {})
    }
}
