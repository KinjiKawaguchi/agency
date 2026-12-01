package agency.android.inbox

import agency.android.client.text.shownLabel
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalConfiguration
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle

@Composable
internal fun inboxTime(value: String): String {
    val locale = LocalConfiguration.current.locales[0]
    return runCatching { DateTimeFormatter.ofLocalizedDateTime(FormatStyle.SHORT).withLocale(locale)
        .withZone(ZoneId.systemDefault()).format(Instant.parse(value)) }.getOrElse { shownLabel(value) }
}
