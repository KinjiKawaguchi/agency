package agency.android.talk

import agency.android.client.talk.TalkableAgent
import agency.android.client.text.shownLabel
import agency.android.inbox.R
import agency.android.inbox.inboxTime
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp

@Composable
internal fun TalkAgentRow(agent: TalkableAgent, canReadMarks: Boolean, words: TalkWords, modifier: Modifier = Modifier, onOpen: () -> Unit) {
    val label = shownLabel(agent.label)
    Column {
        Row(modifier.fillMaxWidth().clickable(onClickLabel = words.text("open", "label" to label), onClick = onOpen)
            .padding(vertical = 12.dp, horizontal = 8.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            AgentMark(agent.state, words)
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Text(label, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text("${shownLabel(agent.org)} / ${shownLabel(agent.teamLabel)}", style = MaterialTheme.typography.labelMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant)
                TalkSnippet(agent, words)
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
                    if (canReadMarks) agent.unread?.takeIf { it > 0 }?.let { unread ->
                        TalkCount(R.drawable.talk_chat, unread, words.count("unread", unread))
                    }
                    if (agent.isAwaitingReply) TalkIcon(R.drawable.talk_clock, words.text("awaitingReply"))
                }
            }
        }
        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
    }
}

@Composable
private fun TalkSnippet(agent: TalkableAgent, words: TalkWords) {
    val last = agent.last
    val snippet = agent.hit?.takeIf { it.kind in setOf("message", "reply") }?.text ?: when (last?.kind) {
        null -> words.text("noConversation")
        "held" -> words.text("held")
        "message", "reply" -> last.text
        else -> null
    }
    snippet?.let { Text(shownLabel(it), maxLines = 2, overflow = TextOverflow.Ellipsis,
        style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant) }
    if (last?.kind in setOf("message", "reply")) Text(
        words.text("last.${last!!.kind}", "when" to inboxTime(last.at)), style = MaterialTheme.typography.labelSmall,
        color = MaterialTheme.colorScheme.onSurfaceVariant)
}
