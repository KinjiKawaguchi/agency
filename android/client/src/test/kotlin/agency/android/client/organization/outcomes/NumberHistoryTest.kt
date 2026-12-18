package agency.android.client.organization.outcomes

import org.junit.Assert.*
import org.junit.Test

/** A second entry for a day replaces the first in every reading, and the first is marked in the history, not hidden. */
class NumberHistoryTest {
    private fun entry(date: String, at: String, kpi: String = "revenue") = NumberEntry(kpi, date, 1.0, at)

    @Test fun anEntryIsReplacedByALaterOneForTheSameKpiAndDay() {
        val history = listOf(entry("2026-12-04", "2026-12-04T10:00:00Z"), entry("2026-12-04", "2026-12-04T09:00:00Z"), entry("2026-12-03", "2026-12-03T09:00:00Z"))
        assertEquals(listOf(false, true, false), replacedIn(history))
    }

    @Test fun anotherKpiOrAnotherDayDoesNotReplace() {
        val history = listOf(entry("2026-12-04", "2026-12-04T10:00:00Z", "cost"), entry("2026-12-04", "2026-12-04T09:00:00Z"), entry("2026-12-05", "2026-12-04T11:00:00Z"))
        assertEquals(listOf(false, false, false), replacedIn(history))
    }

    @Test fun timesAreComparedAsInstantsAndNotAsText() {
        val fraction = listOf(entry("2026-12-04", "2026-12-04T09:00:05Z"), entry("2026-12-04", "2026-12-04T09:00:05.5Z"))
        assertEquals(listOf(true, false), replacedIn(fraction))
        val zone = listOf(entry("2026-12-04", "2026-12-04T09:00:00+09:00"), entry("2026-12-04", "2026-12-04T09:00:00Z"))
        assertEquals("09:00 at +09:00 is 00:00Z, before 09:00Z", listOf(true, false), replacedIn(zone))
    }

    @Test fun twoEntriesOfTheSameInstantReplaceNeitherAndATimeThatIsNotOneTakesNoPart() {
        val same = listOf(entry("2026-12-04", "2026-12-04T09:00:00Z"), entry("2026-12-04", "2026-12-04T09:00:00Z"))
        assertEquals(listOf(false, false), replacedIn(same))
        val broken = listOf(entry("2026-12-04", "later"), entry("2026-12-04", "2026-12-04T09:00:00Z"), entry("2026-12-04", ""))
        assertEquals(listOf(false, false, false), replacedIn(broken))
        assertEquals(emptyList<Boolean>(), replacedIn(emptyList()))
    }
}
