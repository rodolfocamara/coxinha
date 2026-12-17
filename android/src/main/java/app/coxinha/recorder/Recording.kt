package app.coxinha.recorder

import java.io.File
import java.io.OutputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.security.MessageDigest
import java.util.UUID

const val RATE = 48000
const val BYTES_PER_SECOND = RATE * 2L
const val LIMIT = BYTES_PER_SECOND * 7200

internal fun ByteArray.paddedSize() = (size + size % 2).coerceAtLeast(480).also { require(it <= 65536) }

class Recording(val pcm: File) {
    val id = pcm.nameWithoutExtension
    private val info = File(pcm.parentFile, "$id.txt")
    val title get() = info.readLines()[1]
    val started get() = info.readLines()[0].toLong()
    val bytes get() = pcm.length() / 2 * 2
    val closed = File(pcm.parentFile, "$id.closed")

    companion object {
        fun create(dir: File, title: String): Recording {
            val clip = Recording(File(dir, "${UUID.randomUUID()}.pcm"))
            clip.info.outputStream().use {
                it.write("${System.currentTimeMillis() / 1000}\n$title".toByteArray())
                it.fd.sync()
            }
            check(clip.pcm.createNewFile())
            return clip
        }

        fun list(dir: File): List<Recording> = dir.listFiles().orEmpty()
            .filter { it.extension == "pcm" && it.length() >= 2 }
            .map(::Recording).sortedByDescending { it.started }
    }

    fun export(metadata: ByteArray, out: OutputStream) {
        val count = bytes
        require(count in 2..LIMIT)
        val padded = ByteArray(metadata.paddedSize()) { 32 }.also { metadata.copyInto(it) }
        val hash = MessageDigest.getInstance("SHA-256")
        hash.update(padded)
        stream(count) { buf, n -> hash.update(buf, 0, n) }
        val header = ByteBuffer.allocate(84 + padded.size).order(ByteOrder.LITTLE_ENDIAN)
            .put("RIFF".toByteArray()).putInt(count.toInt() + 76 + padded.size)
            .put("WAVEfmt ".toByteArray()).putInt(16).putShort(1).putShort(1)
            .putInt(RATE).putInt(RATE * 2).putShort(2).putShort(16)
            .put("CX01".toByteArray()).putInt(padded.size + 32).put(padded).put(hash.digest())
            .put("data".toByteArray()).putInt(count.toInt())
        out.write(header.array())
        stream(count) { buf, n -> out.write(buf, 0, n) }
    }

    private fun stream(count: Long, consume: (ByteArray, Int) -> Unit) {
        pcm.inputStream().use { input ->
            val buffer = ByteArray(128 * 1024)
            var left = count
            while (left > 0) {
                val n = input.read(buffer, 0, minOf(left, buffer.size.toLong()).toInt())
                check(n > 0)
                consume(buffer, n)
                left -= n
            }
        }
    }
}
