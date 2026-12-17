package app.coxinha.recorder

import org.junit.Assert.assertEquals
import org.junit.Test

class NotePositionsTest {
    @Test fun timestampsPreserveTextAndPointIntoTheRecording() {
        val body = "Draft\n[00:00:00] Start\n[01:02:03] Follow up"
        val marks = notePositions(body, 7200000).toList()
        assertEquals(listOf(0, 3723000), marks.map { it.second })
        assertEquals(listOf("[00:00:00]", "[01:02:03]"), marks.map { body.substring(it.first) })
    }

    @Test fun ignoreInvalidAndOutOfRangeTimes() {
        val body = "[00:60:00] [00:00:60] [00:01:00] [03:00:00] 00:00:10"
        assertEquals(0, notePositions(body, 60000).count())
    }
}
