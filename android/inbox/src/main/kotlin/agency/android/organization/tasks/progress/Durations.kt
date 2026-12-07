package agency.android.organization.tasks.progress

import agency.android.organization.OrganizationWords

private const val MINUTE_SECONDS = 60L
private const val HOUR_SECONDS = 3600L
private const val DAY_SECONDS = 24 * HOUR_SECONDS

/** A span in the unit that reads best, as the web's `formatDuration`: minutes under an hour, hours under two days, days above. */
internal fun formatDuration(seconds: Long, words: OrganizationWords): String = when {
    seconds < HOUR_SECONDS -> "${Math.round(seconds.toDouble() / MINUTE_SECONDS)}${words.text("duration.minute")}"
    seconds < 2 * DAY_SECONDS -> "${tidy(seconds.toDouble() / HOUR_SECONDS)}${words.text("duration.hour")}"
    else -> "${tidy(seconds.toDouble() / DAY_SECONDS)}${words.text("duration.day")}"
}

/** One decimal under ten, none above, and no trailing ".0": 0.5, 1.2, 12. */
internal fun tidy(value: Double): String {
    if (value >= 10) return Math.round(value).toString()
    val tenths = Math.round(value * 10)
    return if (tenths % 10 == 0L) (tenths / 10).toString() else "${tenths / 10}.${tenths % 10}"
}
