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
    if (source.error == null && source.reasonCode == null && source.knownKind != SnapshotSourceKind.UNKNOWN) return
    val fetchedAt = source.fetchedAt
    val message = sourceNoticeText(source, words, fetchedAt?.let { inboxTime(it) })
    OutlinedCard(border = BorderStroke(1.dp, MaterialTheme.colorScheme.error)) {
        Column(Modifier.padding(12.dp)) {
            Text(shownLabel(label), style = MaterialTheme.typography.labelLarge)
            Text(message, style = MaterialTheme.typography.bodySmall)
            TextButton(onClick = onRetry) { Text(words.text("failed.retry")) }
        }
    }
}

/**
 * What a team's notice says of a copy that could not be renewed: when it was read (`whenRead`, none when it never was) and why. When the node gave a code this app knows, the cause is the
 * code's own sentence and none of the node's text is drawn; with no code, or one this app does not know, it is the node's text (one line, cut short), and an unknown code with no text
 * says that the reason is not known. A source with no failure to name (a kind a newer node writes) says that the read failed.
 */
internal fun sourceNoticeText(source: SnapshotSource, words: InboxWords, whenRead: String?): String {
    val code = source.reasonCode
    val error = source.error
    if (error == null && code == null) return words.text("failed.title")
    val known = code?.takeIf { it != ReasonCode.UNKNOWN }
    val text = if (known == null) error?.let(::peerText) else null
    if (text != null) {
        return if (whenRead == null) words.text("replica.neverRead", "reason" to text)
        else words.text("replica.staleCopy", "when" to whenRead, "reason" to text)
    }
    val cause = words.text("reasonCode.${(known ?: ReasonCode.UNKNOWN).wire}")
    return if (whenRead == null) words.text("replica.neverReadFor", "cause" to cause)
    else words.text("replica.staleCopyFor", "when" to whenRead, "cause" to cause)
}
