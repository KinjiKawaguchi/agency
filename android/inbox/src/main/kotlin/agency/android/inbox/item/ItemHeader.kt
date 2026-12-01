package agency.android.inbox.item

import agency.android.client.text.shownLabel
import agency.android.inbox.*
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.dp

@Composable
internal fun ItemHeader(item: RequestItem, words: InboxWords, onBack: (() -> Unit)?, onTeam: () -> Unit, onRetry: () -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        if (onBack != null) TextButton(onClick = onBack) { Text("‹  " + words.text("detail.back")) }
        val teamLabel = "${shownLabel(item.orgLabel)} / ${shownLabel(item.teamLabel)}"
        AssistChip(onClick = onTeam, label = { Text(teamLabel) }, modifier = Modifier.semantics {
            contentDescription = words.text("detail.onlyThisTeam")
        })
        Text(words.text(if (item.request.kind == "question") "kinds.question" else "kinds.decision"),
            style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Text(shownLabel(item.request.title), Modifier.semantics { heading() }, style = MaterialTheme.typography.headlineSmall)
        Text(words.text("detail.from", "name" to item.author, "when" to inboxTime(item.request.createdAt)),
            style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        InboxSourceNotice(item.source, item.teamLabel, words, onRetry)
        if (item.waiting > 0) Text(words.count("detail.blocked", item.waiting), style = MaterialTheme.typography.bodySmall)
    }
}
