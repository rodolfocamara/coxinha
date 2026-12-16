package app.coxinha.recorder

import android.app.job.JobParameters
import android.app.job.JobService
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import java.util.concurrent.Executors

class DeliveryJob : JobService() {
    companion object {
        private val queue = Executors.newSingleThreadExecutor()
    }
    @Volatile private var current: JobParameters? = null

    override fun onStartJob(params: JobParameters): Boolean {
        current = params
        val settings = Delivery(this)
        val generation = settings.generation ?: return false
        queue.execute {
            val active = { current === params && settings.generation == generation }
            var transferFailed = false
            val failed = runCatching {
                val network = checkNotNull(params.network)
                if (!settings.mobile) requireWifi(network)
                val drive = OneDrive(network, active)
                val account = settings.account()
                val auth = drive.refresh(account.getString("client"), account.getString("refresh"))
                if (auth.has("refresh_token"))
                    settings.rotate(generation, account.put("refresh", auth.getString("refresh_token")))
                drive.open(auth.getString("access_token"), account.getString("folder"))
                val key = decode(account.getString("key"))
                for (id in settings.pending()) {
                    if (!active()) break
                    runCatching {
                        transfer(settings, generation, drive, id, key, active)
                    }.onFailure {
                        transferFailed = true
                        if (active() && settings.state(id) != "sent") settings.update(generation, id, "retry")
                    }
                }
            }.isFailure
            mainExecutor.execute {
                if (active()) {
                    if (failed || transferFailed) settings.prefs.edit().putBoolean("failed", true).apply()
                    else settings.prefs.edit().remove("failed").apply()
                    current = null
                    jobFinished(params, settings.pending().isNotEmpty())
                }
            }
        }
        return true
    }

    private fun requireWifi(network: Network) {
        check(getSystemService(ConnectivityManager::class.java).getNetworkCapabilities(network)
            ?.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) == true)
    }

    override fun onStopJob(params: JobParameters): Boolean {
        if (current === params) current = null
        return true
    }
}
