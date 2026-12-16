package app.coxinha.recorder

import android.Manifest
import android.app.Activity
import android.content.ContentValues
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.provider.MediaStore
import android.view.View
import android.view.WindowInsets
import android.widget.*
import org.json.JSONObject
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
    private var previous: Recording? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.main)
        findViewById<View>(android.R.id.content).setOnApplyWindowInsetsListener { view, insets ->
            val margins = insets.getInsets(WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout())
            view.setPadding(margins.left, margins.top, margins.right, margins.bottom)
            insets
        }
        titleField = findViewById(R.id.title)
        action = findViewById(R.id.action)
        stop = findViewById(R.id.stop)
        timer = findViewById(R.id.timer)
        state = findViewById(R.id.state)
        action.setOnClickListener {
            when {
                RecorderService.current != null -> command(if (paused()) RecorderService.RESUME else RecorderService.PAUSE)
                titleField.text.isBlank() -> titleField.error = getString(R.string.required)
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
            intent.putExtra("title", titleField.text.toString().trim().replace(Regex("[\\p{Cntrl}]"), " "))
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
            if (clip != previous) {
                titleField.setText(clip?.title.orEmpty())
                previous = clip
                recordings()
            }
            titleField.isEnabled = clip == null
            timer.text = duration(clip)
            state.setText(RecorderService.status)
            action.setText(if (clip == null) R.string.record else if (paused()) R.string.resume else R.string.pause)
            stop.visibility = if (clip == null) View.GONE else View.VISIBLE
            timer.postDelayed(this, 350)
        }
    }

    override fun onResume() {
        super.onResume()
        recordings()
        refresh.run()
    }

    override fun onPause() {
        timer.removeCallbacks(refresh)
        super.onPause()
    }

    private fun recordings() {
        val list = findViewById<LinearLayout>(R.id.list)
        list.removeAllViews()
        for (clip in Recording.list(filesDir)) {
            if (clip.id == RecorderService.current?.id) continue
            val whenRecorded = DateFormat.getDateTimeInstance().format(Date(clip.started * 1000))
            list.addView(TextView(this).apply {
                textSize = 17f
                setPadding(0, (24 * resources.displayMetrics.density).toInt(), 0, 0)
                text = getString(R.string.clip, clip.title, whenRecorded, duration(clip))
                if (!clip.closed.exists()) append("\n" + getString(R.string.recovered))
            })
            list.addView(Button(this).apply {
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

    private fun export(clip: Recording) {
        val metadata = JSONObject().put("id", clip.id).put("title", clip.title)
            .put("started", clip.started).toString().toByteArray()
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
