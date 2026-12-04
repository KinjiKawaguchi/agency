package agency.android.talk.composer

import agency.android.client.talk.Conversation
import agency.android.client.talk.ConversationEntry
import agency.android.client.text.shownLabel
import agency.android.talk.TalkWords
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.dp

/** Local delivery phases are supplied separately from the node's state. No node reason is displayed. */
@Composable
fun MessageRowStatus(entry: ConversationEntry, conversation: Conversation, words: TalkWords,
    local: String? = null, onRead: () -> Unit, onSendAgain: () -> Unit, onDiscard: () -> Unit,
) {
    val key = when (local) {
        "UNEXPECTED" -> "host.unexpected"
        "REFUSED" -> "message.refused"
        "STOPPED" -> "host.stopped"
        null -> when (entry.state) {
            "refused" -> "message.refused"
            "expired" -> "message.expired"
            "queued" -> if (conversation.state == "away") "message.queuedAway" else "message.queued"
            "delivered" -> null
            else -> if (entry.kind == "message") "message.unknown" else null
        }
        else -> null
    }
    if (key != null) Text(words.text(key, "label" to shownLabel(conversation.label)),
        Modifier.semantics { liveRegion = LiveRegionMode.Polite }, style = MaterialTheme.typography.bodySmall,
        color = MaterialTheme.colorScheme.onSurfaceVariant)
    val rewrite = local in setOf("UNEXPECTED", "REFUSED", "STOPPED") ||
        (local == null && entry.kind == "message" && entry.state in setOf("refused", "expired"))
    if (rewrite) FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        if (local == "UNEXPECTED") TextButton(onClick = onRead) { Text(words.text("retry")) }
        TextButton(onClick = onSendAgain) { Text(words.text("host.sendAgain")) }
        if (local in setOf("UNEXPECTED", "STOPPED"))
            TextButton(onClick = onDiscard) { Text(words.text("host.discard")) }
    }
}
