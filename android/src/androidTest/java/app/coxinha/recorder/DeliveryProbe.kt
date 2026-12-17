package app.coxinha.recorder

import android.app.Activity
import android.app.Instrumentation
import android.app.job.JobScheduler
import android.net.NetworkCapabilities
import android.os.Build
import android.os.Bundle
import org.json.JSONObject
import java.io.File
import java.io.IOException

/** Dedicated emulator only. No Microsoft credentials or real network endpoint. */
class DeliveryProbe : Instrumentation() {
    override fun onCreate(arguments: Bundle?) {
        super.onCreate(arguments)
        start()
    }

    override fun onStart() {
        val result = runCatching { exercise() }
        val response = Bundle().apply {
            putString("proof", result.exceptionOrNull()?.stackTraceToString() ?: "delivery passed")
        }
        finish(if (result.isSuccess) Activity.RESULT_OK else Activity.RESULT_CANCELED, response)
    }

    private fun exercise() {
        check(Build.HARDWARE.startsWith("ranchu") || Build.HARDWARE.startsWith("goldfish"))
        exerciseCloudAdapters()
        val context = targetContext
        val settings = Delivery(context)
        check(!settings.enabled)
        val clip = Recording.create(context.filesDir, "Synthetic transfer")
        val text = "[00:00:01] Synthetic\n- Verify Δ " + "sample ".repeat(100)
        val saved = java.util.concurrent.CompletableFuture<Boolean>()
        clip.saveNotes(text) { saved.complete(it) }
        check(saved.get() && Recording(clip.pcm).notes() == text)
        val samples = ByteArray(FRAGMENT + 96000) { (it % 93).toByte() }
        clip.pcm.writeBytes(samples)
        check(settings.pending().isEmpty())
        val key = ByteArray(32) { it.toByte() }
        settings.connect(JSONObject().put("fixture", true), automatic = false, mobile = false)
        check(settings.account().getBoolean("fixture"))
        check(settings.pending().isEmpty())
        settings.enqueue(clip)
        val job = context.getSystemService(JobScheduler::class.java).allPendingJobs.single()
        check(job.isPersisted && job.requiredNetwork!!.hasTransport(NetworkCapabilities.TRANSPORT_WIFI))
        val generation = checkNotNull(settings.generation)
        val remote = File(context.cacheDir, "delivery.cxr")
        remote.writeBytes(byteArrayOf())
        val fake = object : Relay {
            var confirmed = false
            var failed = false
            override fun create(name: String): String {
                File(context.cacheDir, "delivery.name").writeText(name)
                return "fixture"
            }
            override fun received(name: String, key: ByteArray) = confirmed
            override fun session(url: String) = object : UploadSession {
                override fun offset(total: Long) = remote.length()
                override fun send(offset: Long, bytes: ByteArray, length: Int, total: Long): Long {
                    check(offset == remote.length())
                    if (!failed && offset > 0) {
                        failed = true
                        throw IOException()
                    }
                    remote.outputStreamAppend(bytes, length)
                    return remote.length()
                }
            }
        }
        check(runCatching { context.transfer(settings, generation, fake, clip.id, key) { true } }
            .exceptionOrNull() is IOException)
        check(remote.length() == FRAGMENT.toLong())
        val restored = Delivery(context)
        check(restored.session(clip.id) == "fixture")
        context.transfer(restored, generation, fake, clip.id, key) { true }
        check(restored.state(clip.id) == "sent")
        fake.confirmed = true
        context.transfer(restored, generation, fake, clip.id, key) { true }
        check(restored.state(clip.id) == "received")
        restored.disconnect()
        check(!restored.enabled && restored.pending().isEmpty())
        check(clip.pcm.readBytes().contentEquals(samples))
    }

    private fun File.outputStreamAppend(bytes: ByteArray, length: Int) =
        java.io.FileOutputStream(this, true).use { it.write(bytes, 0, length) }
}
