package app.coxinha.recorder

import android.animation.ValueAnimator
import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.util.AttributeSet
import android.view.View
import kotlin.math.abs
import kotlin.math.log10

internal object Signal {
    private val peaks = FloatArray(96)
    private var cursor = 0
    private var last = 0L
    @Volatile var visible = false

    @Synchronized fun reset() {
        peaks.fill(0f)
        cursor = 0
        last = 0
    }

    @Synchronized fun capture(bytes: ByteArray, count: Int) {
        if (!visible) return
        var peak = 0
        for (i in 0 until count step 2) {
            peak = maxOf(peak, abs((bytes[i].toInt() and 255) or (bytes[i + 1].toInt() shl 8)))
        }
        peaks[cursor] = (1f + log10(peak.coerceAtLeast(1) / 32768f) / 3f).coerceIn(0f, 1f)
        cursor = (cursor + 1) % peaks.size
        last = android.os.SystemClock.uptimeMillis()
    }

    @Synchronized fun read(target: FloatArray): Float {
        for (i in target.indices) target[i] = peaks[(cursor + i) % peaks.size]
        return ((android.os.SystemClock.uptimeMillis() - last) / 100f).coerceIn(0f, 1f)
    }
}

class SignalView(context: Context, attrs: AttributeSet) : View(context, attrs) {
    private val bars = FloatArray(96)
    private val brush = Paint(Paint.ANTI_ALIAS_FLAG).apply { strokeCap = Paint.Cap.ROUND }
    private val density = resources.displayMetrics.density
    var live = false
        set(value) {
            if (field == value) return
            field = value
            invalidate()
        }

    override fun onDraw(canvas: Canvas) {
        val animated = live && ValueAnimator.areAnimatorsEnabled()
        val shift = Signal.read(bars)
        val step = 6f * density
        val center = height * .5f
        val head = width * .81f
        val accent = context.getColor(R.color.accent)
        val muted = context.getColor(R.color.muted)
        brush.strokeWidth = density
        brush.color = context.getColor(R.color.line)
        for (i in 0..(width / step).toInt()) {
            val x = head - (i - 15) * step
            val tick = (if (i % 5 == 0) 6 else 2) * density
            canvas.drawLine(x, center * 1.8f, x, center * 1.8f + tick, brush)
        }
        brush.strokeWidth = 3f * density
        for (i in -15 until bars.size) {
            val x = head - (i + if (animated) shift else 0f) * step
            if (x !in 0f..width.toFloat()) continue
            val level = if (i >= 0 && RecorderService.current != null) bars[bars.lastIndex - i] else 0f
            val h = center * .73f * level + .35f * density
            brush.color = if (i >= 0 && live) accent else muted
            brush.alpha = if (i < 0) 60 else (85 + 170 * x / head).toInt().coerceAtMost(255)
            canvas.drawLine(x, center - h, x, center + h, brush)
        }
        brush.color = accent
        brush.strokeWidth = 1.4f * density
        canvas.drawLine(head, center * .18f, head, center * 1.82f, brush)
        canvas.drawCircle(head, center * .18f, 3f * density, brush)
        if (live && isShown) postInvalidateDelayed(if (animated) 33 else 500)
    }
}
