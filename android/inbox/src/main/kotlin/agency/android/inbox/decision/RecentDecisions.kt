package agency.android.inbox.decision

import agency.android.client.text.*
import agency.android.inbox.InboxWords
import agency.android.inbox.inboxTime
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.dp

data class RecentDecisionGroup(val entries: List<RecentDecision>, val canRetry: Boolean,
    val onRetry: (String) -> Unit, val onDiscard: (String) -> Unit)

@Composable
internal fun RecentDecisions(entries: List<RecentDecision>, searching: Boolean, words: InboxWords, canRetry: Boolean,
    onRetry: (String) -> Unit, onDiscard: (String) -> Unit) {
    var folded by rememberSaveable { mutableStateOf(false) }
    if (entries.isEmpty()) return
    Column(Modifier.fillMaxWidth().testTag("recent-decisions"), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        TextButton(onClick = { folded = !folded }, modifier = Modifier.fillMaxWidth()) {
            Text(if (folded && !searching) "›" else "⌄")
            Text(words.text("decided.title"), Modifier.weight(1f).padding(start = 8.dp).semantics { heading() })
            Text(entries.size.toString())
        }
        if (!folded || searching) entries.forEach { entry ->
            RecentDecisionRow(entry, words, canRetry, { onRetry(entry.command.id) }, { onDiscard(entry.command.id) })
        }
    }
}

@Composable
private fun RecentDecisionRow(entry: RecentDecision, words: InboxWords, canRetry: Boolean, onRetry: () -> Unit, onDiscard: () -> Unit) {
    val title = shownLabel(entry.item.request.title)
    OutlinedCard(Modifier.fillMaxWidth().testTag("recent:${entry.command.id}")) {
        Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(title, style = MaterialTheme.typography.titleSmall)
            Text(entry.choiceLabel?.let { words.text("thread.chose", "choice" to it) } ?: words.text("decided.commentOnly"))
            if (entry.response.text.isNotBlank()) Text(shownText(entry.response.text))
            if (entry.needsAttention) DecisionProblemRow(entry, title, words, canRetry, onRetry, onDiscard)
            Text(inboxTime(entry.createdAt), style = MaterialTheme.typography.bodySmall)
            Text("${shownLabel(entry.item.orgLabel)} / ${shownLabel(entry.item.teamLabel)}", style = MaterialTheme.typography.bodySmall)
        }
    }
}

@Composable
private fun DecisionProblemRow(entry: RecentDecision, title: String, words: InboxWords, canRetry: Boolean,
    onRetry: () -> Unit, onDiscard: () -> Unit) {
    Text(words.text("decided.failed"), color = MaterialTheme.colorScheme.error)
    val result = entry.result
    val detail = when (result) {
        is DecisionResult.Refused -> result.reason.text?.let { words.text("decided.refused", "reason" to shownLabel(it)) }
            ?: words.text("decided.refusedNoReason")
        DecisionResult.Expired -> words.text("decided.expired")
        is DecisionResult.Unexpected -> words.text("decided.unexpected")
        is DecisionResult.Retryable -> if (result.kind == RetryKind.SIGN_IN) words.text("decided.signIn")
            else words.text("decided.failedNote")
        else -> words.text("decided.failedNote")
    }
    Text(detail, style = MaterialTheme.typography.bodySmall)
    if (result is DecisionResult.Retryable) result.reason?.text?.let { Text(shownLabel(it), style = MaterialTheme.typography.bodySmall) }
    if (result !is DecisionResult.Retryable || result.kind == RetryKind.SIGN_IN) {
        Text(words.text("decided.discardNote"), style = MaterialTheme.typography.bodySmall)
    }
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        if (result is DecisionResult.Retryable && result.kind == RetryKind.SEND_AGAIN) Button(onClick = onRetry, enabled = canRetry, modifier = Modifier.semantics {
            contentDescription = words.text("decided.resendFor", "title" to title)
        }) { Text(words.text("decided.resend")) }
        TextButton(onClick = onDiscard, modifier = Modifier.semantics {
            contentDescription = words.text("decided.discardFor", "title" to title)
        }) { Text(words.text("decided.discard")) }
    }
}
