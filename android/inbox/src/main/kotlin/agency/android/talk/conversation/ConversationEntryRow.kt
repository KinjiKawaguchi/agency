package agency.android.talk.conversation

import agency.android.client.talk.ConversationEntry
import agency.android.client.text.shownText
import agency.android.client.text.shownLabel
import agency.android.inbox.LocalInboxWarningColor
import agency.android.inbox.R
import agency.android.inbox.inboxTime
import agency.android.talk.*
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

/** Text stays inside its author's row; held content has a separate, app-drawn mark. */
@Composable
internal fun ConversationEntryRow(entry: ConversationEntry, author: String, words: TalkWords, status: @Composable () -> Unit = {}) {
    val mine = entry.kind == "message"
    val line = MaterialTheme.colorScheme.outline
    Column {
        Row(Modifier.fillMaxWidth().testTag("talk-entry-${entry.id}").drawBehind {
            if (mine) drawLine(line, Offset.Zero, Offset(0f, size.height), 2.dp.toPx())
        }.padding(vertical = 14.dp, horizontal = if (mine) 10.dp else 0.dp),
            horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            TalkIcon(if (mine) R.drawable.talk_person else R.drawable.talk_agent)
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text(if (mine) words.text("youWrote") else shownLabel(author), fontWeight = FontWeight.Bold)
                Text(inboxTime(entry.at), style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant)
                if (entry.kind == "held") HeldReply(words)
                else entry.text?.let { Text(shownText(it), style = MaterialTheme.typography.bodyMedium) }
                status()
            }
        }
        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
    }
}

@Composable
private fun HeldReply(words: TalkWords) {
    val warning = LocalInboxWarningColor.current
    Row(Modifier.testTag("talk-held").drawBehind {
        drawLine(warning, Offset.Zero, Offset(0f, size.height), 3.dp.toPx())
    }.padding(start = 12.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        TalkIcon(R.drawable.talk_lock)
        Text(words.text("held"), color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}
