package app.coxinha.recorder

import java.io.File
import java.io.RandomAccessFile

internal const val FRAGMENT = 10 * 320 * 1024

internal interface UploadSession {
    // Null means the remote upload session expired.
    fun offset(): Long?
    fun send(offset: Long, bytes: ByteArray, length: Int, total: Long): Long
}

internal fun upload(file: File, session: UploadSession, progress: (Int) -> Unit): Boolean {
    var offset = session.offset() ?: return false
    RandomAccessFile(file, "r").use { input ->
        val total = input.length()
        check(offset in 0 until total)
        input.seek(offset)
        val buffer = ByteArray(FRAGMENT)
        while (offset < total) {
            val length = minOf(total - offset, buffer.size.toLong()).toInt()
            input.readFully(buffer, 0, length)
            val next = session.send(offset, buffer, length, total)
            check(next == offset + length)
            offset = next
            progress((100 * offset / total).toInt())
        }
    }
    return true
}
