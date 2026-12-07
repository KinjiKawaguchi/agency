package agency.android.talk.conversation

import agency.android.client.reading.Reading
import agency.android.client.talk.Conversation
import agency.android.client.text.shownLabel
import agency.android.inbox.LocalInboxWarningColor
import agency.android.inbox.R
import agency.android.talk.*
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.dp

@Composable
fun ConversationScreen(state: ConversationState, onBack: () -> Unit, onRefresh: () -> Unit,
    onVisible: (Set<String>) -> Unit, modifier: Modifier = Modifier, active: Boolean = true,
    scrollToEnd: Boolean = true, writing: ConversationWriting? = null,
) {
    if (state.access == TalkAccess.HIDDEN) return
    LaunchedEffect(state.read, state.asking, state.problem) {
        state.conversation?.takeIf { !state.asking && state.problem == null && it.readAt != null }?.let { writing?.onRead?.invoke(it) }
    }
    val words = TalkWords.forLanguage(LocalConfiguration.current.locales[0].language)
    Column(modifier.fillMaxSize().padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            TextButton(onClick = onBack) { Text(words.text("back")) }
            TalkIconButton(R.drawable.talk_refresh, words.text("retry"), !state.asking, onRefresh)
        }
        when {
            state.access == TalkAccess.UNAVAILABLE -> Text(words.text("unavailable"))
            state.problem == ConversationProblem.NOT_FOUND -> Text(words.text("notFound"))
            state.conversation != null -> ConversationBody(state, words, onVisible, active, scrollToEnd, writing)
            state.read == Reading.Loading -> ConversationLoading(words)
            else -> Text(words.text("readFailed"), Modifier.semantics { liveRegion = LiveRegionMode.Polite })
        }
    }
}

@Composable
private fun ColumnScope.ConversationBody(state: ConversationState, words: TalkWords,
    onVisible: (Set<String>) -> Unit, active: Boolean, scrollToEnd: Boolean, writing: ConversationWriting?,
) {
    val conversation = requireNotNull(state.conversation)
    ConversationHeading(conversation, words)
    if (state.asking) LinearProgressIndicator(Modifier.fillMaxWidth())
    if (state.problem != null) Text(words.text("conversation.readFailed"),
        Modifier.semantics { liveRegion = LiveRegionMode.Polite }, color = MaterialTheme.colorScheme.onSurfaceVariant)
    if (conversation.readAt == null) ConversationLoading(words)
    else {
        val known = conversation.entries.map { it.id }.toSet()
        val thread = if (writing == null) conversation else conversation.copy(entries =
            conversation.entries + writing.kept.filterNot { it.id in known })
        ConversationThread(thread, words, onVisible, active && !state.asking, scrollToEnd, Modifier.weight(1f), writing?.row, writing?.showEmpty ?: true)
    }
    writing?.composer?.invoke()
    if (conversation.isAwaitingReply) Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        TalkIcon(R.drawable.talk_clock)
        Text(words.text("waitingFor", "label" to shownLabel(conversation.label)), style = MaterialTheme.typography.bodySmall)
    }
}

@Composable
private fun ConversationHeading(conversation: Conversation, words: TalkWords) {
    Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        AgentMark(conversation.state, words)
        Column {
            Text(shownLabel(conversation.label), Modifier.semantics { heading() }, style = MaterialTheme.typography.titleLarge)
            Text("${shownLabel(conversation.org)} / ${shownLabel(conversation.teamLabel)}",
                style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
    HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
    if (conversation.state == "away") {
        val warning = LocalInboxWarningColor.current
        Column(Modifier.drawBehind { drawLine(warning, Offset.Zero, Offset(0f, size.height), 3.dp.toPx()) }
            .padding(start = 12.dp)) {
            Text(words.text("awayTitle", "label" to shownLabel(conversation.label)), color = warning)
            Text(words.text("away"), style = MaterialTheme.typography.bodySmall)
        }
    }
}

@Composable
private fun ConversationLoading(words: TalkWords) {
    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Text(words.text("reading"))
        LinearProgressIndicator(Modifier.fillMaxWidth().semantics { contentDescription = words.text("reading") })
    }
}
