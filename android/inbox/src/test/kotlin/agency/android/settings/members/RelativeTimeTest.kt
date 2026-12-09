package agency.android.settings.members

import agency.android.settings.SettingsWords
import java.time.Instant
import java.util.Locale
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class RelativeTimeTest {
    private val now = Instant.parse("2026-11-10T12:00:00Z")
    private val en = SettingsWords.forLanguage("en")
    private fun english(then: String) = relativeTime(Instant.parse(then), now, Locale.ENGLISH, en)

    @Test fun withinAMinuteIsJustNowInTheLanguagesOwnWord() {
        assertEquals("just now", english("2026-11-10T11:59:30Z"))
        assertEquals("just now", english("2026-11-10T12:00:29Z"))
        assertEquals("たった今", relativeTime(Instant.parse("2026-11-10T11:59:30Z"), now, Locale.JAPANESE, SettingsWords.forLanguage("ja")))
    }

    @Test fun thenMinutesUpToAnHourHoursUpToTwoDaysAndDays() {
        assertEquals("5 minutes ago", english("2026-11-10T11:55:00Z"))
        assertEquals("59 minutes ago", english("2026-11-10T11:01:00Z"))
        assertEquals("1 hour ago", english("2026-11-10T11:00:00Z"))
        assertEquals("47 hours ago", english("2026-11-08T13:00:00Z"))
        assertEquals("2 days ago", english("2026-11-08T12:00:00Z"))
        assertEquals("8 days ago", english("2026-11-02T09:30:00Z"))
    }

    @Test fun aTimeAheadOfNowSaysSoTheSameWay() {
        assertEquals("in 5 minutes", english("2026-11-10T12:05:00Z"))
        assertEquals("in 3 days", english("2026-11-13T12:00:00Z"))
    }

    @Test fun inJapaneseTheWordsAreJapanese() {
        val ja = SettingsWords.forLanguage("ja")
        assertEquals("5 分前", relativeTime(Instant.parse("2026-11-10T11:55:00Z"), now, Locale.JAPANESE, ja))
        assertNotEquals(english("2026-11-02T09:30:00Z"), relativeTime(Instant.parse("2026-11-02T09:30:00Z"), now, Locale.JAPANESE, ja))
    }
}
