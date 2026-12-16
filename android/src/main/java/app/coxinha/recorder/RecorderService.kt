package app.coxinha.recorder

import android.Manifest
import android.app.*
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.media.*
import android.os.PowerManager
import java.io.FileOutputStream
import kotlin.concurrent.thread

class RecorderService : Service() {
    companion object {
        @Volatile var current: Recording? = null
            private set
        @Volatile var status = R.string.ready
            private set
        const val START = "record"
        const val PAUSE = "pause"
        const val RESUME = "resume"
        const val STOP = "stop"
    }

    private val notifications by lazy { getSystemService(NotificationManager::class.java) }
    private val audio by lazy { getSystemService(AudioManager::class.java) }
    private val lock by lazy {
        getSystemService(PowerManager::class.java)
            .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "coxinha:record")
    }
    @Volatile private var stopping = false
    @Volatile private var paused = false

    override fun onBind(intent: Intent?) = null

    private fun notification(state: Int): Notification {
        val open = PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java),
            PendingIntent.FLAG_IMMUTABLE)
        return Notification.Builder(this, "capture")
            .setSmallIcon(R.drawable.mic).setContentTitle(getString(R.string.app))
            .setContentText(getString(state)).setContentIntent(open)
            .setForegroundServiceBehavior(Notification.FOREGROUND_SERVICE_IMMEDIATE)
            .setOngoing(true).build()
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (current == null) {
            if (intent?.action != START ||
                checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
                stopSelf()
                return START_NOT_STICKY
            }
            try {
                notifications.createNotificationChannel(NotificationChannel(
                    "capture", getString(R.string.recording), NotificationManager.IMPORTANCE_LOW))
                startForeground(1, notification(R.string.recording),
                    ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE)
                val clip = Recording.create(filesDir, requireNotNull(intent.getStringExtra("title")))
                stopping = false
                paused = false
                Signal.reset()
                current = clip
                thread(name = "microphone") { capture(clip) }
            } catch (_: Exception) {
                status = R.string.error
                current = null
                stopSelf()
            }
        } else when (intent?.action) {
            PAUSE -> paused = true
            RESUME -> paused = false
            STOP -> stopping = true
        }
        return START_NOT_STICKY
    }

    override fun onDestroy() {
        stopping = true
        super.onDestroy()
    }

    private fun update(state: Int) {
        status = state
        notifications.notify(1, notification(state))
    }

    private fun capture(clip: Recording) {
        var result = R.string.ready
        try {
            FileOutputStream(clip.pcm, true).use { out ->
                while (!stopping && clip.bytes < LIMIT) {
                    if (paused) {
                        Thread.sleep(80)
                        continue
                    }
                    val interrupted = record(out)
                    out.fd.sync()
                    if (interrupted) paused = true
                    if (paused) update(if (interrupted) R.string.interruption else R.string.paused)
                }
            }
            if (clip.bytes >= LIMIT) result = R.string.limit
            clip.closed.createNewFile()
        } catch (_: Exception) {
            result = R.string.error
        } finally {
            mainExecutor.execute {
                status = result
                current = null
                if (clip.closed.exists()) {
                    val delivery = Delivery(this)
                    if (delivery.automatic) delivery.enqueue(clip)
                }
                stopForeground(STOP_FOREGROUND_REMOVE)
                stopSelf()
            }
        }
    }

    private fun callActive() = audio.mode == AudioManager.MODE_IN_CALL ||
        audio.mode == AudioManager.MODE_IN_COMMUNICATION

    private fun record(out: FileOutputStream): Boolean {
        if (callActive()) return true
        check(checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED)
        val recorder = AudioRecord.Builder()
            .setAudioSource(MediaRecorder.AudioSource.MIC)
            .setAudioFormat(AudioFormat.Builder().setSampleRate(RATE)
                .setChannelMask(AudioFormat.CHANNEL_IN_MONO)
                .setEncoding(AudioFormat.ENCODING_PCM_16BIT).build())
            .setBufferSizeInBytes(RATE).build()
        try {
            lock.acquire(7_260_000L)
            recorder.startRecording()
            check(recorder.recordingState == AudioRecord.RECORDSTATE_RECORDING)
            update(R.string.recording)
            var position = out.channel.position()
            var synced = position
            val buffer = ByteArray(9600)
            while (!paused && !stopping && position < LIMIT) {
                val n = recorder.read(buffer, 0, minOf(buffer.size.toLong(), LIMIT - position).toInt())
                if (callActive() || recorder.activeRecordingConfiguration?.isClientSilenced == true)
                    return true
                check(n > 0 && n % 2 == 0)
                out.write(buffer, 0, n)
                Signal.capture(buffer, n)
                position += n
                if (position - synced >= BYTES_PER_SECOND) {
                    out.fd.sync()
                    synced = position
                }
            }
            return false
        } finally {
            recorder.release()
            if (lock.isHeld) lock.release()
        }
    }
}
