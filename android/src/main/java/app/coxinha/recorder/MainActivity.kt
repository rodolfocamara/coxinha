package app.coxinha.recorder

import android.Manifest
import android.app.Activity
import android.app.AlertDialog
import android.content.ContentValues
import android.content.Intent
import android.content.SharedPreferences
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.provider.MediaStore
import android.view.View
import android.view.WindowInsets
import android.widget.*
import java.text.DateFormat
import java.util.Date
import java.util.Locale
import kotlin.concurrent.thread

class MainActivity : Activity() {
    private lateinit var titleField: EditText
    private lateinit var action: Button
    private lateinit var stop: Button
    private lateinit var timer: TextView
    private lateinit var state: TextView
    private val delivery by lazy { Delivery(this) }
    private val listener = SharedPreferences.OnSharedPreferenceChangeListener { _, key ->
        if (key == null || key.startsWith("state/") || key == "failed") recordings()
    }
    private var previous: Recording? = null
    private val notes by lazy { NoteEditor(this) { duration(RecorderService.current) } }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.main)
        findViewById<View>(android.R.id.content).setOnApplyWindowInsetsListener { view, insets ->
            val margins = insets.getInsets(WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout())
            view.setPadding(margins.left, margins.top, margins.right, margins.bottom)
            insets
        }
        findViewById<Button>(R.id.settings).setOnClickListener {
            startActivity(Intent(this, DeliveryActivity::class.java))
        }
        titleField = findViewById(R.id.title)
        action = findViewById(R.id.action)
        stop = findViewById(R.id.stop)
        timer = findViewById(R.id.timer)
        state = findViewById(R.id.state)
        action.setOnClickListener {
            when {
                RecorderService.current != null -> command(if (paused()) RecorderService.RESUME else RecorderService.PAUSE)
                else -> startRecording()
            }
        }
        stop.setOnClickListener { command(RecorderService.STOP) }
    }

    private fun startRecording() {
        val permissions = mutableListOf(Manifest.permission.RECORD_AUDIO)
        if (Build.VERSION.SDK_INT >= 33) permissions.add(Manifest.permission.POST_NOTIFICATIONS)
        if (permissions.any { checkSelfPermission(it) != PackageManager.PERMISSION_GRANTED })
            requestPermissions(permissions.toTypedArray(), 1)
        else command(RecorderService.START)
    }

    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<out String>, results: IntArray) {
        super.onRequestPermissionsResult(requestCode, permissions, results)
        if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED)
            command(RecorderService.START)
        else Toast.makeText(this, R.string.permission, Toast.LENGTH_LONG).show()
    }

    private fun command(action: String) {
        val intent = Intent(this, RecorderService::class.java).setAction(action)
        if (action == RecorderService.START) {
            val title = titleField.text.toString().trim().ifEmpty {
                getString(R.string.default_title, DateFormat.getDateTimeInstance(DateFormat.SHORT, DateFormat.SHORT).format(Date()))
            }
            intent.putExtra("title", title.replace(Regex("[\\p{Cntrl}]"), " "))
            startForegroundService(intent)
        } else startService(intent)
    }

    private fun paused() = RecorderService.status == R.string.paused ||
        RecorderService.status == R.string.interruption

    private fun duration(clip: Recording?): String {
        val seconds = (clip?.bytes ?: 0L) / BYTES_PER_SECOND
        return String.format(Locale.ROOT, "%02d:%02d:%02d", seconds / 3600, seconds / 60 % 60, seconds % 60)
    }

    private val refresh = object : Runnable {
        override fun run() {
            val clip = RecorderService.current
            val wave = findViewById<SignalView>(R.id.wave)
            if (clip != previous) {
                titleField.setText(clip?.title.orEmpty())
                previous = clip
                notes.bind(clip)
                if (android.animation.ValueAnimator.areAnimatorsEnabled()) {
                    wave.alpha = 0.55f
                    wave.scaleX = 0.96f
                    wave.animate().alpha(1f).scaleX(1f).setDuration(220).start()
                }
                wave.invalidate()
                recordings()
            }
            wave.live = clip != null && !paused()
            titleField.isEnabled = clip == null
            timer.text = duration(clip)
            state.setText(RecorderService.status)
            action.setText(if (clip == null) R.string.record else if (paused()) R.string.resume else R.string.pause)
            stop.visibility = if (clip == null) View.GONE else View.VISIBLE
            timer.postDelayed(this, if (clip == null) 500 else 250)
        }
    }

    override fun onResume() {
        super.onResume()
        Signal.visible = true
        delivery.schedule()
        delivery.prefs.registerOnSharedPreferenceChangeListener(listener)
        findViewById<Button>(R.id.settings).setText(if (delivery.enabled) R.string.provider else R.string.local)
        recordings()
        refresh.run()
    }

    override fun onPause() {
        Signal.visible = false
        findViewById<SignalView>(R.id.wave).live = false
        delivery.prefs.unregisterOnSharedPreferenceChangeListener(listener)
        timer.removeCallbacks(refresh)
        super.onPause()
    }

    private fun recordings() {
        val list = findViewById<LinearLayout>(R.id.list)
        list.removeAllViews()
        val clips = Recording.list(filesDir)
        if (clips.none { it.id != RecorderService.current?.id }) {
            list.addView(TextView(this).apply {
                setPadding(0, dp(16), 0, 0)
                setText(R.string.empty)
                setTextColor(getColor(R.color.muted))
            })
        }
        if (delivery.prefs.getBoolean("failed", false)) list.addView(TextView(this).apply { setText(R.string.delay) })
        for (clip in clips) {
            if (clip.id == RecorderService.current?.id) continue
            val whenRecorded = DateFormat.getDateTimeInstance().format(Date(clip.started * 1000))
            list.addView(TextView(this).apply {
                setTextColor(getColor(R.color.ink))
                textSize = 17f
                setPadding(0, (24 * resources.displayMetrics.density).toInt(), 0, 0)
                text = getString(R.string.clip, clip.title, whenRecorded, duration(clip))
                if (!clip.closed.exists()) append("\n" + getString(R.string.recovered))
            })
            if (clip.hasNotes) list.addView(link().apply {
                layoutParams = LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT)
                setText(R.string.note_view)
                setOnClickListener {
                    AlertDialog.Builder(this@MainActivity).setTitle(R.string.notes)
                        .setMessage(clip.notes()).setPositiveButton(R.string.done, null).show()
                }
            })
            val actions = LinearLayout(this).apply { gravity = android.view.Gravity.CENTER_VERTICAL }
            list.addView(actions)
            if (delivery.enabled) {
                val stage = delivery.state(clip.id)
                actions.addView(link().apply {
                    text = when (stage) {
                        null -> getString(R.string.send)
                        "queued" -> getString(if (delivery.mobile) R.string.queued else R.string.wifi)
                        "sent" -> getString(R.string.sent)
                        "encrypting" -> getString(R.string.encrypting)
                        "received" -> getString(R.string.received)
                        "retry" -> getString(R.string.retry)
                        else -> getString(R.string.progress, stage.substringAfter('/'))
                    }
                    isEnabled = stage != "received"
                    setOnClickListener {
                        if (stage == null) delivery.enqueue(clip) else delivery.schedule(force = true)
                    }
                })
            }
            actions.addView(link().apply {
                setText(R.string.export)
                setOnClickListener {
                    isEnabled = false
                    setText(R.string.exporting)
                    thread {
                        val result = runCatching { export(clip) }
                        runOnUiThread {
                            isEnabled = true
                            setText(R.string.export)
                            Toast.makeText(context, if (result.isSuccess) R.string.exported else R.string.failed,
                                Toast.LENGTH_LONG).show()
                        }
                    }
                }
            })
        }
    }

    private fun dp(size: Int) = (size * resources.displayMetrics.density).toInt()

    private fun link() = Button(this, null, android.R.attr.borderlessButtonStyle).apply {
        layoutParams = LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f)
        gravity = android.view.Gravity.START or android.view.Gravity.CENTER_VERTICAL
        minHeight = dp(48)
        setPadding(0, 0, dp(6), 0)
        isAllCaps = false
        setTextColor(getColor(R.color.accent))
    }

    private fun export(clip: Recording) {
        val metadata = clip.metadata()
        val values = ContentValues().apply {
            put(MediaStore.Downloads.DISPLAY_NAME, "Coxinha-${clip.id}.wav")
            put(MediaStore.Downloads.MIME_TYPE, "audio/wav")
            put(MediaStore.Downloads.RELATIVE_PATH, "Download/Coxinha")
            put(MediaStore.Downloads.IS_PENDING, 1)
        }
        val uri = checkNotNull(contentResolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values))
        try {
            checkNotNull(contentResolver.openOutputStream(uri)).use { clip.export(metadata, it) }
            values.clear()
            values.put(MediaStore.Downloads.IS_PENDING, 0)
            check(contentResolver.update(uri, values, null, null) == 1)
        } catch (e: Exception) {
            contentResolver.delete(uri, null, null)
            throw e
        }
    }
}
