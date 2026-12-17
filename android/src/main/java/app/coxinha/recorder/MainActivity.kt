package app.coxinha.recorder

import android.Manifest
import android.app.Activity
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
import android.view.inputmethod.InputMethodManager
import kotlin.concurrent.thread

class MainActivity : Activity() {
    private lateinit var titleField: EditText
    private lateinit var action: Button
    private lateinit var stop: Button
    private lateinit var timer: TextView
    private lateinit var state: TextView
    private val delivery by lazy { Delivery(this) }
    private val history by lazy { History(this) { showMeeting(it) } }
    private val player by lazy { Playback(this) }
    private val notes by lazy { NoteEditor(this) { RecorderService.current?.duration ?: clock(0) } }
    private var previous: Recording? = null
    private var selected: Recording? = null
    private var browsing = true
    private var exporting: String? = null
    private val listener = SharedPreferences.OnSharedPreferenceChangeListener { _, key ->
        if (key == null || key.startsWith("state/") || key == "failed") updateDelivery()
    }

    private fun view(id: Int) = findViewById<View>(id)
    private fun label(id: Int) = findViewById<TextView>(id)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.main)
        view(R.id.root).setOnApplyWindowInsetsListener { root, insets ->
            val margins = insets.getInsets(WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout()
                or WindowInsets.Type.ime())
            root.setPadding(margins.left, margins.top, margins.right, margins.bottom)
            view(R.id.wave).show(!insets.isVisible(WindowInsets.Type.ime()) &&
                resources.configuration.screenHeightDp >= 540)
            insets
        }
        view(R.id.settings).setOnClickListener { startActivity(Intent(this, DeliveryActivity::class.java)) }
        view(R.id.create).setOnClickListener { showMeeting(null) }
        view(R.id.back).setOnClickListener { showHistory() }
        view(R.id.export).setOnClickListener { selected?.let { exportSaved(it) } }
        view(R.id.send).setOnClickListener {
            selected?.let {
                if (delivery.state(it.id) == null) delivery.enqueue(it) else delivery.schedule(force = true)
            }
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
        stop.setOnClickListener {
            hideKeyboard()
            command(RecorderService.STOP)
        }
        previous = RecorderService.current
        val saved = savedInstanceState?.getString("selected")
        if (saved != null) {
            val clip = Recording.list(filesDir).find { it.id == saved }
            if (clip != null) showMeeting(clip) else showHistory()
        } else if (savedInstanceState?.getBoolean("browsing") == false ||
            (savedInstanceState == null && previous != null)) {
            titleField.setText(savedInstanceState?.getString("draft"))
            showMeeting(null)
        } else showHistory()
        if (Build.VERSION.SDK_INT >= 33) {
            onBackInvokedDispatcher.registerOnBackInvokedCallback(0) { goBack() }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        if (RecorderService.current != null) showMeeting(null)
    }

    override fun onSaveInstanceState(outState: Bundle) {
        outState.putString("selected", selected?.id)
        outState.putBoolean("browsing", browsing)
        outState.putString("draft", titleField.text.toString())
        super.onSaveInstanceState(outState)
    }

    @Deprecated("For Android 12")
    override fun onBackPressed() = goBack()

    private fun goBack() {
        if (browsing) moveTaskToBack(true) else showHistory()
    }

    private fun hideKeyboard() {
        currentFocus?.clearFocus()
        getSystemService(InputMethodManager::class.java).hideSoftInputFromWindow(view(R.id.root).windowToken, 0)
    }

    private fun showHistory() {
        hideKeyboard()
        player.close()
        selected = null
        browsing = true
        notes.bind(null)
        view(R.id.meeting).show(false)
        view(R.id.history).show(true)
        populate()
    }

    private fun populate() {
        val current = RecorderService.current
        history.render(Recording.list(filesDir).filterNot { it.id == current?.id })
        updateDelivery()
        updateTime()
    }

    private fun showMeeting(saved: Recording?) {
        hideKeyboard()
        player.close()
        selected = saved
        browsing = false
        view(R.id.history).show(false)
        val page = view(R.id.meeting)
        page.show(true)
        if (android.animation.ValueAnimator.areAnimatorsEnabled()) {
            page.translationY = 20f * resources.displayMetrics.density
            page.alpha = 0.4f
            page.animate().translationY(0f).alpha(1f).setDuration(180).start()
        }
        val current = RecorderService.current
        val clip = saved ?: current
        titleField.show(clip == null)
        label(R.id.name).show(clip != null)
        label(R.id.name).text = clip?.title
        label(R.id.date).show(clip != null)
        if (clip != null) {
            val date = DateFormat.getDateTimeInstance(DateFormat.MEDIUM, DateFormat.SHORT).format(clip.date)
            label(R.id.date).text = if (saved != null) getString(R.string.recorded_at, date, clip.duration) else date
        }
        view(R.id.hint).show(clip == null)
        notes.bind(if (saved == null) current else null)
        view(R.id.saved_heading).show(saved != null)
        view(R.id.saved_notes).show(saved != null)
        view(R.id.player).show(saved != null && current == null)
        view(R.id.transport).show(saved == null)
        view(R.id.transfer).show(saved != null)
        view(R.id.instructions).show(saved != null)
        if (saved != null) {
            val body = saved.notes().ifBlank { getString(R.string.no_notes) }
            state.setText(if (saved.closed.exists()) R.string.saved_here else R.string.recovered)
            if (current == null) player.bind(saved, body) else label(R.id.saved_notes).text = body
        }
        view(R.id.content).scrollTo(0, 0)
        updateDelivery()
        updateTime()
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
            timer.removeCallbacks(refresh)
            timer.postDelayed(refresh, 120)
        } else startService(intent)
    }

    private fun paused() = RecorderService.status == R.string.paused ||
        RecorderService.status == R.string.interruption

    private fun updateTime() {
        val clip = RecorderService.current
        val wave = findViewById<SignalView>(R.id.wave)
        Signal.visible = !browsing && selected == null && clip != null
        wave.live = Signal.visible && !paused()
        if (browsing) {
            label(R.id.create).text = if (clip == null) getString(R.string.new_recording)
                else getString(R.string.return_to, clip.duration)
        } else if (selected == null) {
            timer.text = clip?.duration ?: clock(0)
            val status = RecorderService.status
            if (state.text != getString(status)) state.setText(status)
            val caption = if (clip == null) R.string.record else if (paused()) R.string.resume else R.string.pause
            if (action.tag != caption) {
                action.tag = caption
                action.setText(caption)
                val icon = if (clip == null) R.drawable.mic else if (paused()) R.drawable.play else R.drawable.pause
                action.setCompoundDrawablesWithIntrinsicBounds(icon, 0, 0, 0)
            }
            stop.show(clip != null)
        }
    }

    private val refresh = object : Runnable {
        override fun run() {
            val clip = RecorderService.current
            if (clip !== previous) {
                val finished = previous?.takeIf { clip == null && it.bytes > 0 }
                previous = clip
                if (clip != null) titleField.setText("")
                if (browsing) populate() else showMeeting(selected ?: finished)
                if (RecorderService.status == R.string.error || RecorderService.status == R.string.limit)
                    Toast.makeText(this@MainActivity, RecorderService.status, Toast.LENGTH_LONG).show()
            }
            updateTime()
            if (clip != null || !browsing && selected == null) timer.postDelayed(this, 250)
        }
    }

    override fun onResume() {
        super.onResume()
        delivery.schedule()
        delivery.prefs.registerOnSharedPreferenceChangeListener(listener)
        if (browsing) populate() else updateDelivery()
        refresh.run()
    }

    override fun onPause() {
        Signal.visible = false
        player.close()
        findViewById<SignalView>(R.id.wave).live = false
        delivery.prefs.unregisterOnSharedPreferenceChangeListener(listener)
        timer.removeCallbacks(refresh)
        super.onPause()
    }

    private fun updateDelivery() {
        label(R.id.settings).setText(if (delivery.enabled) delivery.provider else R.string.local)
        view(R.id.delay).show(delivery.prefs.getBoolean("failed", false))
        val clip = selected ?: return
        label(R.id.export).apply {
            isEnabled = exporting == null
            setText(if (exporting == clip.id) R.string.exporting else R.string.export)
        }
        val send = label(R.id.send)
        send.show(delivery.enabled)
        val stage = delivery.state(clip.id)
        send.isEnabled = stage != "received"
        send.text = when (stage) {
            null -> getString(R.string.send, getString(delivery.provider))
            "queued" -> getString(if (delivery.mobile) R.string.queued else R.string.wifi)
            "sent" -> getString(R.string.sent)
            "encrypting" -> getString(R.string.encrypting)
            "received" -> getString(R.string.received)
            "retry" -> getString(R.string.retry)
            else -> getString(R.string.progress, stage.substringAfter('/'))
        }
    }

    private fun exportSaved(clip: Recording) {
        exporting = clip.id
        updateDelivery()
        thread {
            val result = runCatching { export(clip) }
            runOnUiThread {
                exporting = null
                updateDelivery()
                Toast.makeText(this, if (result.isSuccess) R.string.exported else R.string.failed,
                    Toast.LENGTH_LONG).show()
            }
        }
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
