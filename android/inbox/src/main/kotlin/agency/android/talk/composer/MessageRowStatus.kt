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

/**
 * Local delivery phases are supplied separately from the node's state. A message the team's node did not take says why in the web's
 * sentence for its refusal (`refusalOf`); the node's own words are never shown.
 */
@Composable
fun MessageRowStatus(entry: ConversationEntry, conversation: Conversation, words: TalkWords,
    local: String? = null, onRead: () -> Unit, onSendAgain: () -> Unit, onDiscard: () -> Unit,
) {
    val line = statusLine(entry, conversation, words, local)
    if (line != null) Text(line, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, style = MaterialTheme.typography.bodySmall,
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

/** What the line under a message says: where it is, or why it did not arrive; nothing for one that was delivered. */
internal fun statusLine(entry: ConversationEntry, conversation: Conversation, words: TalkWords, local: String? = null): String? {
    val label = "label" to shownLabel(conversation.label)
    // A row the node holds says what the node says: what is kept here for it is on its way only until the node's own copy is read.
    val phase = local.takeUnless { it == "QUEUED" && entry.state != null }
    return when (phase) {
        "UNEXPECTED" -> words.text("host.unexpected")
        "REFUSED" -> words.text("host.refused")
        "STOPPED" -> words.text("host.stopped")
        "QUEUED" -> words.text("host.sending")
        null -> when (entry.state) {
            "refused" -> refusalLine(refusalOf(entry.reason), words)
            "expired" -> refusalLine(MessageRefusal.Kind.EXPIRED, words)
            "queued" -> words.text(if (conversation.state == "away") "message.queuedAway" else "message.queued", label)
            "delivered" -> null
            else -> if (entry.kind == "message") words.text("message.unknown") else null
        }
        else -> null
    }
}
