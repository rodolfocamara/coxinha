package app.coxinha.recorder

private val timestamp = Regex("""\[(\d{2}):([0-5]\d):([0-5]\d)]""")

internal fun notePositions(body: String, durationMs: Int) = timestamp.findAll(body).mapNotNull {
    val (h, m, s) = it.destructured
    val ms = ((h.toInt() * 60 + m.toInt()) * 60 + s.toInt()) * 1000
    if (ms < durationMs) it.range to ms else null
}
