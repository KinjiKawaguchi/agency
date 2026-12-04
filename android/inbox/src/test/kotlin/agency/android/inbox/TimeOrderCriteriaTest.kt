package agency.android.inbox

import org.junit.Assert.assertEquals
import org.junit.Ignore
import org.junit.Test

class TimeOrderCriteriaTest {
    @Test fun unreadableTimesSortAfterKnownTimesWithoutChangingTheInput() {
        val entry = fixtureInbox().entries().first { it.request != null }
        val invalid = listOf("", "x", "9999999999999999", "2026-13-45T25:00:00Z", "2026-12-01T02:00:00+01:00", "2026-12-01t12:00:00z", "+10000-01-01T00:00:00Z")
            .mapIndexed { index, at -> entry.copy(key = "unknown-$index", lastAt = at) }
        val old = entry.copy(key = "old", lastAt = "2026-12-01T01:00:00Z")
        val recent = entry.copy(key = "recent", lastAt = "2026-12-01T01:30:00Z")
        val tie = entry.copy(key = "tie", lastAt = "2026-12-01T01:00:00Z")
        val entries = invalid + listOf(old, recent, tie)
        val before = entries.map { it.key }
        for (order in InboxOrder.entries) {
            val rows = sections(entries, InboxConditions(order = order), emptySet()).single().rows
            assertEquals(listOf("recent", "old", "tie") + invalid.map { it.key }, rows.map { it.key })
        }
        assertEquals(before, entries.map { it.key })
    }
}
