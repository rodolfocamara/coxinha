package app.coxinha.recorder

import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.io.OutputStream
import java.io.RandomAccessFile
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.security.MessageDigest

class RecordingTest {
    @get:Rule val folder = TemporaryFolder()

    @Test fun interruptedClipSurvivesFailedExportAndPartialSample() {
        val clip = Recording.create(folder.root, "Fixture")
        val samples = byteArrayOf(1, 2, 3, 4, 5)
        clip.pcm.writeBytes(samples)
        val recovered = Recording.list(folder.root).single()
        assertEquals("Fixture", recovered.title)
        assertFalse(recovered.closed.exists())
        val metadata = "{}".toByteArray()
        assertThrows(IOException::class.java) {
            recovered.export(metadata, object : OutputStream() {
                override fun write(b: Int) = throw IOException()
            })
        }
        val output = ByteArrayOutputStream()
        recovered.export(metadata, output)
        val wav = output.toByteArray()
        assertArrayEquals(samples, clip.pcm.readBytes())
        assertArrayEquals(samples.copyOf(4), wav.copyOfRange(564, wav.size))
        val hash = MessageDigest.getInstance("SHA-256")
        hash.update(wav, 44, 480)
        hash.update(wav, 564, 4)
        assertArrayEquals(hash.digest(), wav.copyOfRange(524, 556))
    }

    @Test fun extendedMetadataHasEvenPaddingAndSharesTheAudioHash() {
        val clip = Recording.create(folder.root, "Synthetic")
        clip.pcm.writeBytes(byteArrayOf(1, 2))
        val data = ByteArray(8193) { 65 }
        val out = ByteArrayOutputStream()
        clip.export(data, out)
        val bytes = out.toByteArray()
        val header = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN)
        assertEquals(bytes.size - 8, header.getInt(4))
        assertEquals(8194 + 32, header.getInt(40))
        assertEquals(32, bytes[44 + data.size].toInt())
        assertEquals(2, header.getInt(bytes.size - 6))
        val hash = MessageDigest.getInstance("SHA-256")
        hash.update(bytes, 44, 8194)
        hash.update(clip.pcm.readBytes())
        assertArrayEquals(hash.digest(), bytes.copyOfRange(8238, 8270))
        assertThrows(IllegalArgumentException::class.java) { clip.export(ByteArray(65537), out) }
    }

    @Test fun fullTwoHoursStreamWithoutBufferingTheFile() {
        val clip = Recording.create(folder.root, "Duration")
        RandomAccessFile(clip.pcm, "rw").use { it.setLength(LIMIT) }
        var size = 0L
        clip.export("{}".toByteArray(), object : OutputStream() {
            override fun write(b: Int) = error("unexpected byte write")
            override fun write(buf: ByteArray, off: Int, len: Int) {
                if (size == 0L) {
                    val header = ByteBuffer.wrap(buf).order(ByteOrder.LITTLE_ENDIAN)
                    assertEquals(691200000, header.getInt(560))
                    assertEquals(691200556, header.getInt(4))
                }
                size += len
            }
        })
        assertEquals(691200564L, size)
    }
}
