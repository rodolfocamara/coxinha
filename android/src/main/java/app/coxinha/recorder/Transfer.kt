package app.coxinha.recorder

import android.content.Context
import java.io.File
import java.util.UUID

internal interface Relay {
    fun create(name: String): String
    fun received(name: String, key: ByteArray): Boolean
    fun session(url: String): UploadSession
}

internal fun Context.transfer(
    settings: Delivery, generation: String, drive: Relay, id: String,
    key: ByteArray, active: () -> Boolean
) {
    var name = settings.prefs.getString("name/$id", null)
    val file = settings.staging(id)
    if (name != null && drive.received(name, key)) {
        settings.update(generation, id, "received", url = "")
        file.delete()
        return
    }
    if (settings.state(id) == "sent") return
    if (name == null || !file.isFile) {
        val clip = Recording(File(filesDir, "$id.pcm"))
        check(RecorderService.current?.id != id)
        settings.update(generation, id, "encrypting")
        val fresh = UUID.randomUUID().toString()
        val temp = File(noBackupFilesDir, "$id.part")
        try {
            temp.outputStream().use {
                clip.seal(clip.metadata(), it, key, fresh)
                it.fd.sync()
            }
            check(active() && temp.renameTo(file))
            settings.update(generation, id, "queued", fresh, "")
            name = fresh
        } finally {
            temp.delete()
        }
    }
    var url = settings.session(id)
    if (url == null) {
        url = drive.create(name)
        settings.update(generation, id, "queued", url = url)
    }
    val complete = upload(file, drive.session(url)) {
        check(active())
        settings.update(generation, id, "uploading/$it")
    }
    settings.update(generation, id, if (complete) "sent" else "retry", url = "")
    if (complete) file.delete()
}
