package app.coxinha.recorder

import java.io.DataOutputStream
import java.io.OutputStream
import java.nio.ByteBuffer
import java.util.Base64
import javax.crypto.Cipher
import javax.crypto.Mac
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.SecretKeySpec

internal fun encode(bytes: ByteArray): String = Base64.getUrlEncoder().withoutPadding().encodeToString(bytes)
internal fun decode(value: String): ByteArray = Base64.getUrlDecoder().decode(value)

internal fun sign(key: ByteArray, message: String): ByteArray =
    Mac.getInstance("HmacSHA256").run {
        init(SecretKeySpec(key, "HmacSHA256"))
        doFinal(message.toByteArray())
    }

// A snapshot gets a fresh random name even when retrying after losing local staging.
internal fun Recording.seal(metadata: ByteArray, output: OutputStream, key: ByteArray, name: String) {
    val header = ByteBuffer.allocate(12).put("CXR1".toByteArray()).putLong(bytes + 84 + metadata.paddedSize()).array()
    val fileKey = SecretKeySpec(sign(key, "file/$name"), "AES")
    val sink = DataOutputStream(output)
    sink.write(header)
    val chunks = object : OutputStream() {
        val block = ByteArray(1024 * 1024)
        var used = 0
        var index = 0L

        override fun write(b: Int) = write(byteArrayOf(b.toByte()))

        override fun write(b: ByteArray, off: Int, len: Int) {
            var copied = 0
            while (copied < len) {
                val n = minOf(block.size - used, len - copied)
                System.arraycopy(b, off + copied, block, used, n)
                used += n
                copied += n
                if (used == block.size) flush()
            }
        }

        override fun flush() {
            if (used == 0) return
            val nonce = ByteBuffer.allocate(12).putInt(0).putLong(index++).array()
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(Cipher.ENCRYPT_MODE, fileKey, GCMParameterSpec(128, nonce))
            cipher.updateAAD(header)
            sink.write(cipher.doFinal(block, 0, used))
            used = 0
        }
    }
    export(metadata, chunks)
    chunks.flush()
}
