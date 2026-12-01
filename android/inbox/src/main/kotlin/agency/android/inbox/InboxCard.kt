package agency.android.inbox

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import agency.android.client.text.shownLabel
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp

@Composable
internal fun InboxCard(entry: InboxEntry, ui: InboxListState, words: InboxWords, wide: Boolean, manyOrgs: Boolean, onOpen: (InboxEntry) -> Unit) {
    val unread = ui.seen.unread(entry)
    val query = ui.conditions.query
    val locale = LocalConfiguration.current.locales[0]
    val whenRead = runCatching { DateTimeFormatter.ofLocalizedDateTime(FormatStyle.SHORT).withLocale(locale)
        .withZone(ZoneId.systemDefault()).format(Instant.parse(entry.lastAt)) }.getOrElse { shownLabel(entry.lastAt) }
    val border = if (ui.selected == entry.key) MaterialTheme.colorScheme.tertiary else MaterialTheme.colorScheme.outlineVariant
    OutlinedCard(onClick = { onOpen(entry) }, modifier = Modifier.fillMaxWidth(), border = BorderStroke(1.dp, border),
        colors = CardDefaults.outlinedCardColors(containerColor = MaterialTheme.colorScheme.surface)) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            val place = if (entry.teamLabel == null) entry.orgLabel else if (manyOrgs) "${entry.orgLabel} / ${entry.teamLabel}" else entry.teamLabel
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(marked(place, query), Modifier.weight(1f), style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                Text(whenRead, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
            Text(marked(entry.title, query), style = MaterialTheme.typography.titleMedium, maxLines = 3, overflow = TextOverflow.Ellipsis)
            if (wide && entry.firstLine.isNotBlank()) Text(marked(entry.firstLine, query), maxLines = 2, overflow = TextOverflow.Ellipsis,
                style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
            searchHit(entry, query, words)?.let { hit ->
                Surface(color = MaterialTheme.colorScheme.surfaceVariant, shape = MaterialTheme.shapes.small) {
                    Text(marked(hit.label + hit.text, query), Modifier.padding(8.dp), style = MaterialTheme.typography.bodySmall)
                }
            }
            val meta = listOfNotNull(entry.author?.let { words.text("card.from", "name" to it) },
                if (entry.posts > 1) words.count("card.posts", entry.posts) else null,
                if (entry.waiting > 0) words.count("card.waiting", entry.waiting) else null,
                if (entry.request == null) words.text("card.signOnRoot") else null).joinToString(" · ")
            Text(marked(meta, query), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            if (unread > 0) Text(words.count("card.newReplies", unread), color = MaterialTheme.colorScheme.tertiary,
                style = MaterialTheme.typography.labelMedium)
        }
    }
}

@Composable
internal fun marked(text: String, query: String): AnnotatedString {
    val color = MaterialTheme.colorScheme.primaryContainer
    return buildAnnotatedString {
        append(text)
        matchRanges(text, query).forEach { addStyle(SpanStyle(background = color, fontWeight = FontWeight.Bold), it.first, it.last + 1) }
    }
}
