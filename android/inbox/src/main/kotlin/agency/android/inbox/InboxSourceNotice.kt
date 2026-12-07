package agency.android.inbox

import agency.android.client.inbox.*
import agency.android.client.text.*
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp

@Composable
internal fun InboxSourceNotice(source: SnapshotSource, label: String, words: InboxWords, onRetry: () -> Unit) {
    if (source.error == null && source.knownKind != SnapshotSourceKind.UNKNOWN) return
    val error = source.error
    val fetchedAt = source.fetchedAt
    val message = if (error == null) words.text("failed.title") else if (fetchedAt == null)
        words.text("replica.neverRead", "reason" to shownLabel(error)) else
        words.text("replica.staleCopy", "when" to inboxTime(fetchedAt), "reason" to shownLabel(error))
    OutlinedCard(border = BorderStroke(1.dp, MaterialTheme.colorScheme.error)) {
        Column(Modifier.padding(12.dp)) {
            Text(shownLabel(label), style = MaterialTheme.typography.labelLarge)
            Text(message, style = MaterialTheme.typography.bodySmall)
            TextButton(onClick = onRetry) { Text(words.text("failed.retry")) }
        }
    }
}
