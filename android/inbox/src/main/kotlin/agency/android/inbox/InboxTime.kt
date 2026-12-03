package agency.android.inbox

import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalConfiguration
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle

internal fun inboxInstant(value: String): Instant? = runCatching { Instant.parse(value) }.getOrNull()

@Composable
internal fun inboxTime(value: String): String {
    val locale = LocalConfiguration.current.locales[0]
    val unknown = InboxWords.forLanguage(locale.language).text("time.unknown")
    val instant = inboxInstant(value) ?: return unknown
    return runCatching { DateTimeFormatter.ofLocalizedDateTime(FormatStyle.SHORT).withLocale(locale)
        .withZone(ZoneId.systemDefault()).format(instant) }.getOrElse { unknown }
}
