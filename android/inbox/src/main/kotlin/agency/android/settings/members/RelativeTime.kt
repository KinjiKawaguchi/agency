package agency.android.settings.members

import agency.android.settings.SettingsWords
import android.icu.text.RelativeDateTimeFormatter
import android.icu.text.RelativeDateTimeFormatter.Direction
import android.icu.text.RelativeDateTimeFormatter.RelativeUnit
import java.time.Duration
import java.time.Instant
import java.util.Locale

/**
 * When something happened, as the web says it: just now within a minute, then in minutes, in hours up to two days, and in days. A time ahead of now says so the same way;
 * the formatter is the platform's, so the wording is the language's own.
 */
internal fun relativeTime(then: Instant, now: Instant, locale: Locale, words: SettingsWords): String =
    relativeTime(then, now, locale, words.text("time.justNow"))

/** The same, for a screen whose words are not the settings': `justNow` is what it says within a minute. */
internal fun relativeTime(then: Instant, now: Instant, locale: Locale, justNow: String): String {
    val delta = Duration.between(now, then)
    val size = delta.abs()
    if (size < Duration.ofMinutes(1)) return justNow
    val direction = if (delta.isNegative) Direction.LAST else Direction.NEXT
    val (count, unit) = when {
        size < Duration.ofHours(1) -> Math.round(size.toMillis() / 60_000.0) to RelativeUnit.MINUTES
        size < Duration.ofDays(2) -> Math.round(size.toMillis() / 3_600_000.0) to RelativeUnit.HOURS
        else -> Math.round(size.toMillis() / 86_400_000.0) to RelativeUnit.DAYS
    }
    return RelativeDateTimeFormatter.getInstance(locale).format(count.toDouble(), direction, unit)
}
