package agency.android.talk.conversation

import agency.android.client.talk.Conversation
import agency.android.talk.TalkWords
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.dp

/** Only rows whose bottom actually reached the viewport are read, including a tall row's end. */
internal fun visibleEntryIds(info: LazyListLayoutInfo): Set<String> = info.visibleItemsInfo.filter {
    it.key is String && it.offset + it.size > info.viewportStartOffset && it.offset + it.size <= info.viewportEndOffset
}.map { it.key as String }.toSet()

@Composable
internal fun ConversationThread(conversation: Conversation, words: TalkWords, onVisible: (Set<String>) -> Unit,
    active: Boolean, scrollToEnd: Boolean, modifier: Modifier,
    rowStatus: (@Composable (agency.android.client.talk.ConversationEntry) -> Unit)? = null, showEmpty: Boolean = true,
) {
    val entries = conversation.entries.filter { it.kind in setOf("message", "reply", "held") }
    var showAll by remember(conversation.key) { mutableStateOf(false) }
    var positioned by remember(conversation.key) { mutableStateOf(false) }
    val shown = if (showAll) entries else entries.takeLast(8)
    val list = rememberLazyListState()
    val report by rememberUpdatedState(onVisible)
    DisposableEffect(conversation.key) { onDispose { report(emptySet()) } }
    LaunchedEffect(active, shown, conversation.key) {
        if (!active) report(emptySet())
        if (active) snapshotFlow { visibleEntryIds(list.layoutInfo) }.collect { report(it) }
    }
    LaunchedEffect(entries.isNotEmpty()) {
        if (!positioned && entries.isNotEmpty()) {
            if (scrollToEnd) list.scrollToItem(shown.lastIndex)
            positioned = true
        }
    }
    Column(modifier.fillMaxWidth()) {
        if (!showAll && entries.size > 8) Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            TextButton(onClick = { showAll = true }) { Text(words.text("earlier", "count" to entries.size - 8)) }
            TextButton(onClick = { showAll = true; list.requestScrollToItem(0) }) { Text(words.text("toFirst")) }
        }
        if (entries.isEmpty()) {
            if (showEmpty) Text(words.text("nothingWritten"), Modifier.weight(1f).padding(top = 16.dp))
            else Spacer(Modifier.weight(1f))
        }
        else LazyColumn(Modifier.weight(1f).fillMaxWidth().testTag("talk-thread").semantics {
            contentDescription = words.text("conversationWith", "label" to conversation.label)
        }, state = list, verticalArrangement = Arrangement.Bottom) {
            items(shown, key = { it.id }) { ConversationEntryRow(it, conversation.label, words) { rowStatus?.invoke(it) } }
        }
    }
}
