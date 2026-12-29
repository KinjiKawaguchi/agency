package agency.android.talk

import agency.android.client.talk.*
import agency.android.inbox.InboxWords
import agency.android.talk.conversation.*
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.LocalSaveableStateRegistry
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.unit.dp

/** One admitted client owns the whole talk view. None of its search or conversation state is saved. `reads` is where the
 * blocking reads run. */
@Composable
fun TalkWorkspace(client: Conversations, selected: ConversationKey?, onSelect: (ConversationKey?) -> Unit,
    onDenied: () -> Unit, modifier: Modifier = Modifier, active: Boolean = true, refresh: Long = 0, readMarks: ReadMarkGate? = null,
    writing: @Composable (Conversation, TalkableAgent?, () -> Unit) -> ConversationWriting? = { _, _, _ -> null },
    reads: kotlin.coroutines.CoroutineContext = kotlinx.coroutines.Dispatchers.IO,
    /** Counts the times the app came to the front again: the open conversation is then read again, unless it is being read. */
    returns: Long = 0,
    /** What else the host reads when the list is pulled. */
    onListPulled: () -> Unit = {},
    unreachable: String? = null,
) = key(client) {
    val scope = rememberCoroutineScope()
    val marks = readMarks ?: remember { ReadMarkGate() }
    val list = remember { TalkListSession(client, scope, reads) }
    DisposableEffect(list) { onDispose { list.close() } }
    val state by list.state.collectAsState()
    OnRefresh(refresh) { list.refresh() }
    LaunchedEffect(state.access) { if (state.access == TalkAccess.HIDDEN) onDenied() }
    CompositionLocalProvider(LocalSaveableStateRegistry provides null) {
        BoxWithConstraints(modifier.fillMaxSize()) {
            val split = maxWidth >= 720.dp
            Row(Modifier.fillMaxSize()) {
                if (split || selected == null) Box(if (split) Modifier.width(340.dp) else Modifier.weight(1f)) {
                    TalkListScreen(state, list::changeQuery, { list.readAgain(); onListPulled() }, { onSelect(it) }, unreachable = unreachable)
                }
                if (split) VerticalDivider()
                if (selected != null) Box(Modifier.weight(1f)) {
                    key(selected) {
                        val reader = remember { ConversationSession(client, selected, scope,
                            { list.marked(selected, it) }, { list.close(); onDenied() }, marks, reads) }
                        DisposableEffect(reader) { onDispose { reader.close() } }
                        val conversation by reader.state.collectAsState()
                        OnRefresh(refresh) { reader.refresh() }
                        OnRefresh(returns) { if (!reader.state.value.asking) reader.refresh() }
                        ConversationScreen(conversation, { onSelect(null) }, reader::refresh, reader::visible,
                            active = active, writing = conversation.conversation?.let { answer ->
                                writing(answer, state.answer.rows?.agents?.firstOrNull { it.key == selected }, reader::refresh)
                            })
                    }
                } else if (split) Text(InboxWords.forLanguage(LocalConfiguration.current.locales[0].language)
                    .text("detail.nothingOpen"), Modifier.weight(1f).padding(24.dp), color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
    }
}

@Composable
fun TalkNavigation(selected: Boolean, onSelect: (Boolean) -> Unit) {
    val words = TalkWords.forLanguage(LocalConfiguration.current.locales[0].language)
    Row {
        TextButton(onClick = { onSelect(false) }, enabled = selected) { Text(words.text("nav.inbox")) }
        TextButton(onClick = { onSelect(true) }, enabled = !selected) { Text(words.text("nav.talk")) }
    }
}

@Composable
private fun OnRefresh(value: Long, refresh: () -> Unit) {
    var seen by remember { mutableLongStateOf(value) }
    LaunchedEffect(value) { if (value != seen) { seen = value; refresh() } }
}
