package agency.android.organization.tasks.progress

import agency.android.organization.OrganizationWords
import org.junit.Assert.assertEquals
import org.junit.Test

/** The web's `formatDuration`, for the same spans. */
class DurationsTest {
    @Test fun aSpanIsWrittenInTheUnitThatReadsBest() {
        val en = OrganizationWords.forLanguage("en")
        val ja = OrganizationWords.forLanguage("ja")
        assertEquals("1m", formatDuration(30, en))
        assertEquals("59m", formatDuration(3540, en))
        assertEquals("1h", formatDuration(3600, en))
        assertEquals("1.5h", formatDuration(5400, en))
        assertEquals("47h", formatDuration(2 * 86400 - 3600, en))
        assertEquals("2d", formatDuration(2 * 86400, en))
        assertEquals("1.5時間", formatDuration(5400, ja))
        assertEquals("12", tidy(12.4)); assertEquals("0.5", tidy(0.5)); assertEquals("1.2", tidy(1.24)); assertEquals("10", tidy(9.96))
    }
}
