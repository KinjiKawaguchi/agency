package agency.android.settings.notices

import agency.android.client.notices.Destination
import agency.android.client.notices.DestinationKind
import agency.android.client.notices.DestinationList
import agency.android.settings.SettingsWords
import agency.android.settings.members.relativeTime
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import java.time.Instant

/** How many places the node sends notices to: the browsers and the apps together. */
fun destinationCount(list: DestinationList): Int = list.destinations.size

/**
 * The browsers and apps the node sends notices to, in the node's order (the browsers first): each by the name it registered with, what kind it is and when it registered. Nothing that
 * could identify an endpoint or a token is read, so none is drawn. A node that sends nowhere says so.
 */
@Composable
fun DestinationsPane(list: DestinationList, words: SettingsWords, modifier: Modifier = Modifier, now: () -> Instant = Instant::now) {
    val locale = LocalConfiguration.current.locales[0]
    val at = now()
    Column(modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(20.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
        if (list.destinations.isEmpty()) Text(words.text("notices.none"), Modifier.testTag("destinations-none"), style = MaterialTheme.typography.bodyLarge)
        list.destinations.forEach { destination ->
            Column(Modifier.testTag("destination-${destination.kind.name.lowercase()}-${destination.id}"), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(destination.label, style = MaterialTheme.typography.bodyLarge)
                KindLines(destination, at, locale, words)
            }
        }
    }
}

/** The kind and when it registered, as two lines of the pane: no word of ours joins them. */
@Composable
private fun KindLines(destination: Destination, at: Instant, locale: java.util.Locale, words: SettingsWords) {
    val kind = words.text(if (destination.kind == DestinationKind.BROWSER) "notices.kinds.browser" else "notices.kinds.app")
    Text(kind, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
    Text(words.text("notices.registered", "when" to relativeTime(destination.registeredAt, at, locale, words)), style = MaterialTheme.typography.bodySmall,
        color = MaterialTheme.colorScheme.onSurfaceVariant)
}
