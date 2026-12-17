package app.coxinha.recorder

import android.app.job.JobInfo
import android.app.job.JobScheduler
import android.content.ComponentName
import android.content.Context
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import org.json.JSONObject
import java.io.File
import java.security.KeyStore
import java.util.UUID
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

private const val ALIAS = "recorder-delivery"
private const val JOB = 14

private fun key(): SecretKey {
    val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
    return store.getKey(ALIAS, null) as? SecretKey ?: KeyGenerator.getInstance("AES", "AndroidKeyStore").run {
        init(KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM).setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256).build())
        generateKey()
    }
}

private fun protect(value: String): String = Cipher.getInstance("AES/GCM/NoPadding").run {
    init(Cipher.ENCRYPT_MODE, key())
    encode(iv + doFinal(value.toByteArray()))
}

private fun reveal(value: String): String = Cipher.getInstance("AES/GCM/NoPadding").run {
    val data = decode(value)
    init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(128, data, 0, 12))
    String(doFinal(data, 12, data.size - 12))
}

internal class Delivery(private val context: Context) {
    val prefs = context.getSharedPreferences("delivery", Context.MODE_PRIVATE)
    private val scheduler = context.getSystemService(JobScheduler::class.java)
    val enabled get() = prefs.contains("account")
    val provider get() = when (prefs.getString("provider", null)) {
        GOOGLE -> R.string.google_drive
        DAV -> R.string.webdav
        else -> R.string.provider
    }
    val automatic get() = prefs.getBoolean("automatic", false)
    val mobile get() = prefs.getBoolean("mobile", false)
    val generation get() = prefs.getString("generation", null)
    fun state(id: String) = prefs.getString("state/$id", null)
    fun staging(id: String) = File(context.noBackupFilesDir, "$id.cxr")
    fun account() = JSONObject(reveal(checkNotNull(prefs.getString("account", null))))
    fun session(id: String) = prefs.getString("session/$id", null)?.let(::reveal)
    fun pending() = prefs.all.keys.filter { it.startsWith("state/") }
        .map { it.substringAfter('/') }.filter { state(it) != "received" }

    fun connect(account: JSONObject, automatic: Boolean, mobile: Boolean) = synchronized(Delivery::class.java) {
        check(!enabled)
        check(prefs.edit().putString("generation", UUID.randomUUID().toString())
            .putString("provider", account.optString("provider", MICROSOFT))
            .putString("account", protect(account.toString())).putBoolean("automatic", automatic)
            .putBoolean("mobile", mobile).commit())
    }

    fun update(generation: String, id: String, state: String, name: String? = null, url: String? = null) =
        synchronized(Delivery::class.java) {
            check(this.generation == generation)
            val edit = prefs.edit().putString("state/$id", state)
            if (name != null) edit.putString("name/$id", name)
            if (url != null) edit.putString("session/$id", url.takeIf { it.isNotEmpty() }?.let(::protect))
            check(edit.commit())
        }

    fun rotate(generation: String, account: JSONObject) = synchronized(Delivery::class.java) {
        check(this.generation == generation)
        check(prefs.edit().putString("account", protect(account.toString())).commit())
    }

    fun disconnect() = synchronized(Delivery::class.java) {
        scheduler.cancel(JOB)
        for (id in pending()) {
            staging(id).delete()
            File(context.noBackupFilesDir, "$id.part").delete()
        }
        prefs.edit().clear().apply()
    }

    fun enqueue(clip: Recording) = synchronized(Delivery::class.java) {
        if (!enabled || clip.bytes == 0L) return@synchronized
        val fresh = state(clip.id) == null
        if (fresh) prefs.edit().putString("state/${clip.id}", "queued").apply()
        schedule(force = fresh || state(clip.id) == "retry")
    }

    fun schedule(force: Boolean = false) {
        if (!enabled || pending().isEmpty() || (!force && scheduler.getPendingJob(JOB) != null)) return
        val network = NetworkRequest.Builder().addCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
        if (!mobile) network.addTransportType(NetworkCapabilities.TRANSPORT_WIFI)
        val info = JobInfo.Builder(JOB, ComponentName(context, DeliveryJob::class.java))
            .setRequiredNetwork(network.build()).setPersisted(true)
            .setBackoffCriteria(60000, JobInfo.BACKOFF_POLICY_LINEAR).build()
        if (scheduler.schedule(info) != JobScheduler.RESULT_SUCCESS)
            prefs.edit().putBoolean("failed", true).apply()
    }
}
