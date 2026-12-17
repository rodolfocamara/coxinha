package app.coxinha.recorder

import android.app.Activity
import android.graphics.Typeface
import android.view.Gravity
import android.view.View
import android.widget.LinearLayout
import android.widget.TextView
import java.text.DateFormat
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.util.Date
import java.util.Locale

internal fun clock(seconds: Long): String =
    String.format(Locale.ROOT, "%02d:%02d:%02d", seconds / 3600, seconds / 60 % 60, seconds % 60)

internal val Recording.duration get() = clock(bytes / BYTES_PER_SECOND)
internal val Recording.date get() = Date(started * 1000)
internal fun View.show(visible: Boolean) { visibility = if (visible) View.VISIBLE else View.GONE }

internal class History(private val host: Activity, private val select: (Recording) -> Unit) {
    private val list = host.findViewById<LinearLayout>(R.id.list)
    private fun dp(value: Int) = (value * host.resources.displayMetrics.density).toInt()
    private fun label(value: String, size: Float, color: Int = R.color.muted) = TextView(host).apply {
        text = value
        textSize = size
        setTextColor(host.getColor(color))
    }

    fun render(clips: List<Recording>) {
        list.removeAllViews()
        list.gravity = if (clips.isEmpty()) Gravity.CENTER else Gravity.TOP
        if (clips.isEmpty()) {
            list.addView(label(host.getString(R.string.empty), 17f).apply {
                gravity = Gravity.CENTER
                setCompoundDrawablesWithIntrinsicBounds(0, R.drawable.empty, 0, 0)
                compoundDrawablePadding = dp(22)
                layoutParams = LinearLayout.LayoutParams(-1, -2)
            })
            return
        }
        val today = LocalDate.now()
        var previous: LocalDate? = null
        for (clip in clips) {
            val day = Instant.ofEpochSecond(clip.started).atZone(ZoneId.systemDefault()).toLocalDate()
            if (day != previous) {
                val heading = when (day) {
                    today -> host.getString(R.string.today)
                    today.minusDays(1) -> host.getString(R.string.yesterday)
                    else -> DateFormat.getDateInstance(DateFormat.MEDIUM).format(clip.date)
                }
                list.addView(label(heading, 14f, R.color.accent).apply {
                    isAccessibilityHeading = true
                    setPadding(0, dp(24), 0, dp(6))
                })
                previous = day
            }
            list.addView(row(clip))
            list.addView(View(host).apply { setBackgroundColor(host.getColor(R.color.line)) }, -1, dp(1))
        }
    }

    private fun row(clip: Recording) = LinearLayout(host).apply {
        gravity = Gravity.CENTER_VERTICAL
        setPadding(0, dp(16), 0, dp(16))
        isFocusable = true
        isScreenReaderFocusable = true
        setBackgroundResource(android.R.drawable.list_selector_background)
        setOnClickListener { select(clip) }
        addView(android.widget.ImageView(host).apply {
            setImageResource(R.drawable.sound)
        }, LinearLayout.LayoutParams(dp(24), dp(24)).apply { marginEnd = dp(14) })
        val time = DateFormat.getTimeInstance(DateFormat.SHORT).format(clip.date)
        addView(LinearLayout(host).apply {
            orientation = LinearLayout.VERTICAL
            addView(label(clip.title, 18f, R.color.ink).apply {
                typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
                maxLines = 2
                ellipsize = android.text.TextUtils.TruncateAt.END
            })
            val meta = if (clip.hasNotes) host.getString(R.string.row_notes, time) else time
            addView(label(meta, 14f).apply { setPadding(0, dp(4), 0, 0) })
            if (!clip.closed.exists()) addView(label(host.getString(R.string.recovered), 14f, R.color.accent))
        }, LinearLayout.LayoutParams(0, -2, 1f))
        addView(label(clip.duration, 14f).apply {
            setPadding(dp(8), 0, 0, 0)
            fontFeatureSettings = "tnum"
            setCompoundDrawablesWithIntrinsicBounds(0, 0, R.drawable.next, 0)
            compoundDrawablePadding = dp(4)
        })
    }
}
