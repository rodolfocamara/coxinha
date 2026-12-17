package app.coxinha.recorder

import java.io.File
import java.io.RandomAccessFile

internal const val FRAGMENT = 10 * 320 * 1024

internal interface UploadSession {
    val fragment: Int get() = FRAGMENT
    // Null means the remote upload session expired.
    fun offset(total: Long): Long?
    fun send(offset: Long, bytes: ByteArray, length: Int, total: Long): Long
}

internal fun upload(file: File, session: UploadSession, progress: (Int) -> Unit): Boolean {
    RandomAccessFile(file, "r").use { input ->
        val total = input.length()
        var offset = session.offset(total) ?: return false
        check(offset in 0..total)
        input.seek(offset)
        val buffer = ByteArray(session.fragment)
        while (offset < total) {
            val length = minOf(total - offset, buffer.size.toLong()).toInt()
            input.readFully(buffer, 0, length)
            val next = session.send(offset, buffer, length, total)
            check(next in (offset + 1)..(offset + length))
            if (next < offset + length) input.seek(next)
            offset = next
            progress((100 * offset / total).toInt())
        }
    }
    return true
}
