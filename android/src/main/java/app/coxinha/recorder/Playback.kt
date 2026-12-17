package app.coxinha.recorder

import android.app.Activity
import android.media.*
import android.text.SpannableString
import android.text.method.LinkMovementMethod
import android.text.style.ClickableSpan
import android.view.View
import android.widget.ImageButton
import android.widget.SeekBar
import android.widget.TextView
import android.widget.Toast
import java.io.RandomAccessFile
import java.nio.ByteBuffer
import java.nio.ByteOrder

// Present the original PCM as seekable WAV without creating a second recording.
internal class PcmSource(clip: Recording) : MediaDataSource() {
    private val file = RandomAccessFile(clip.pcm, "r")
    private val byteCount: Int = clip.bytes.toInt()
    private val header: ByteArray = ByteBuffer.allocate(44).order(ByteOrder.LITTLE_ENDIAN)
        .put("RIFF".toByteArray()).putInt(byteCount + 36).put("WAVEfmt ".toByteArray())
        .putInt(16).putShort(1).putShort(1).putInt(RATE).putInt(BYTES_PER_SECOND.toInt())
        .putShort(2).putShort(16).put("data".toByteArray()).putInt(byteCount).array()

    override fun getSize(): Long = byteCount.toLong() + header.size

    @Synchronized override fun readAt(position: Long, buffer: ByteArray, offset: Int, length: Int): Int {
        if (position < 0 || position >= getSize()) return -1
        val count = minOf(length.toLong(), getSize() - position).toInt()
        val prefix = (header.size - position.toInt()).coerceIn(0, count)
        if (prefix > 0) header.copyInto(buffer, offset, position.toInt(), position.toInt() + prefix)
        if (count > prefix) {
            file.seek(position + prefix - header.size)
            file.readFully(buffer, offset + prefix, count - prefix)
        }
        return count
    }

    @Synchronized override fun close() = file.close()
}

internal class Playback(private val host: Activity) {
    private val play = host.findViewById<ImageButton>(R.id.play)
    private val seek = host.findViewById<SeekBar>(R.id.seek)
    private val elapsed = host.findViewById<TextView>(R.id.elapsed)
    private val audio = host.getSystemService(AudioManager::class.java)
    private val attributes = AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA)
        .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH).build()
    private val focus = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN_TRANSIENT)
        .setAudioAttributes(attributes).setOnAudioFocusChangeListener { if (it < 0) pause() }.build()
    private var player: MediaPlayer? = null
    private var source: PcmSource? = null
    private var ready = false

    init {
        seek.setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
            override fun onStartTrackingTouch(bar: SeekBar) {}
            override fun onStopTrackingTouch(bar: SeekBar) {
                if (ready) player?.seekTo(bar.progress.toLong(), MediaPlayer.SEEK_CLOSEST)
            }
            override fun onProgressChanged(bar: SeekBar, value: Int, user: Boolean) {
                elapsed.text = clock(value / 1000L)
            }
        })
    }

    fun bind(clip: Recording, notes: String) {
        close()
        seek.max = (clip.bytes * 1000 / BYTES_PER_SECOND).toInt()
        seek.progress = 0
        elapsed.text = clock(0)
        val body = SpannableString(notes)
        for ((range, ms) in notePositions(notes, seek.max)) {
            body.setSpan(object : ClickableSpan() {
                override fun onClick(widget: View) {
                    seek.progress = ms
                    if (ready) player?.seekTo(ms.toLong(), MediaPlayer.SEEK_CLOSEST)
                }
            }, range.first, range.last + 1, android.text.Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        }
        host.findViewById<TextView>(R.id.saved_notes).apply {
            text = body
            movementMethod = LinkMovementMethod.getInstance()
        }
        play.setOnClickListener {
            if (ready && player?.isPlaying == true) pause()
            else if (ready) start()
            else runCatching {
                play.isEnabled = false
                val input = PcmSource(clip)
                source = input
                val p = MediaPlayer()
                player = p
                p.setAudioAttributes(attributes)
                p.setDataSource(input)
                p.setOnPreparedListener {
                    if (it === player) {
                        ready = true
                        play.isEnabled = true
                        if (seek.progress > 0) it.seekTo(seek.progress)
                        start()
                    }
                }
                p.setOnCompletionListener {
                    if (it === player) {
                        pause()
                        it.seekTo(0)
                        seek.progress = 0
                    }
                }
                p.setOnErrorListener { failed, _, _ ->
                    if (failed === player) error()
                    true
                }
                p.prepareAsync()
            }.onFailure { error() }
        }
    }

    private fun start() {
        if (audio.requestAudioFocus(focus) != AudioManager.AUDIOFOCUS_REQUEST_GRANTED) return error()
        player?.start()
        play.setImageResource(R.drawable.pause)
        play.contentDescription = host.getString(R.string.pause)
        play.post(tick)
    }

    private val tick = object : Runnable {
        override fun run() {
            if (!ready || player?.isPlaying != true) return
            if (!seek.isPressed) seek.progress = player!!.currentPosition
            play.postDelayed(this, 250)
        }
    }

    private fun pause() {
        if (ready && player?.isPlaying == true) player?.pause()
        play.removeCallbacks(tick)
        audio.abandonAudioFocusRequest(focus)
        play.setImageResource(R.drawable.play)
        play.contentDescription = host.getString(R.string.play)
    }

    private fun error() {
        close()
        Toast.makeText(host, R.string.play_error, Toast.LENGTH_SHORT).show()
    }

    fun close() {
        ready = false
        player?.release()
        player = null
        source?.close()
        source = null
        play.isEnabled = true
        pause()
    }
}
