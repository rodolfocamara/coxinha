package app.coxinha.recorder

import android.app.Activity
import android.text.Editable
import android.text.TextWatcher
import android.view.View
import android.widget.Button
import android.widget.EditText
import android.widget.TextView
import android.widget.Toast
import org.json.JSONObject
import java.io.File
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.Executors

private val writer = Executors.newSingleThreadExecutor()
private val drafts = ConcurrentHashMap<File, String>()
private val Recording.noteFile get() = File(pcm.parentFile, "$id.md")
internal val Recording.hasNotes get() = drafts[noteFile]?.isNotBlank() ?: (noteFile.length() > 0)
internal fun Recording.notes() = drafts[noteFile] ?: noteFile.let { if (it.exists()) it.readText() else "" }

internal fun Recording.saveNotes(body: String, done: (Boolean) -> Unit) {
    val file = noteFile
    drafts[file] = body
    writer.execute {
        if (drafts[file] != body) return@execute
        val saved = runCatching {
            val tmp = File(file.parentFile, "$id.md.tmp")
            tmp.outputStream().use {
                it.write(body.toByteArray())
                it.fd.sync()
            }
            check(tmp.renameTo(file))
            drafts.remove(file, body)
        }.isSuccess
        done(saved)
    }
}

internal fun Recording.metadata(): ByteArray {
    val data = JSONObject().put("id", id).put("title", title).put("started", started)
    val text = notes()
    if (text.isBlank()) return data.toString().toByteArray()
    // Make older fixed-size receivers reject notes instead of silently dropping them.
    return data.put("notes", text).toString().padEnd(482).toByteArray()
}

internal class NoteEditor(private val activity: Activity, private val time: () -> String) {
    private val panel = activity.findViewById<View>(R.id.note_panel)
    private val field = activity.findViewById<EditText>(R.id.notes)
    private val status = activity.findViewById<TextView>(R.id.note_status)
    private var clip: Recording? = null

    init {
        activity.findViewById<Button>(R.id.stamp).setOnClickListener {
            val mark = (if (field.text.isEmpty() || field.text.last() == '\n') "" else "\n") + "[" + time() + "] "
            if (field.length() + mark.length > 8192) {
                Toast.makeText(activity, R.string.note_limit, Toast.LENGTH_SHORT).show()
            } else {
                field.append(mark)
                field.requestFocus()
                field.setSelection(field.length())
            }
        }
        field.addTextChangedListener(object : TextWatcher {
            override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) {}
            override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) {}
            override fun afterTextChanged(edit: Editable) {
                val active = clip ?: return
                val text = edit.toString()
                status.setText(R.string.note_progress)
                active.saveNotes(text) { ok ->
                    activity.runOnUiThread {
                        if (clip === active && field.text.toString() == text) {
                            if (ok) status.text = activity.getString(R.string.note_saved, text.length)
                            else status.setText(R.string.note_failed)
                        }
                    }
                }
            }
        })
    }

    fun bind(recording: Recording?) {
        clip = null
        field.clearFocus()
        field.setText(recording?.notes().orEmpty())
        field.setSelection(field.length())
        status.setText(R.string.note_info)
        panel.visibility = if (recording == null) View.GONE else View.VISIBLE
        clip = recording
    }
}
