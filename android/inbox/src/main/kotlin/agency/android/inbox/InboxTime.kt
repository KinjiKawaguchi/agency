package agency.android.inbox

import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalConfiguration
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle

private val wireTime = Regex("[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(\\.[0-9]+)?Z")

internal fun inboxInstant(value: String): Instant? = if (wireTime.matches(value)) runCatching { Instant.parse(value) }.getOrNull() else null

@Composable
fun inboxTime(value: String): String {
    val locale = LocalConfiguration.current.locales[0]
    val unknown = InboxWords.forLanguage(locale.language).text("time.unknown")
    val instant = inboxInstant(value) ?: return unknown
    return runCatching { DateTimeFormatter.ofLocalizedDateTime(FormatStyle.SHORT).withLocale(locale)
        .withZone(ZoneId.systemDefault()).format(instant) }.getOrElse { unknown }
}
