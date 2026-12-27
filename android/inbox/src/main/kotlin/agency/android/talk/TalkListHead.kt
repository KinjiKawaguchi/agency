package agency.android.talk

import agency.android.client.reading.Reading
import agency.android.inbox.R
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.dp

@Composable
internal fun TalkListHead(state: TalkListState, words: TalkWords, onQuery: (String) -> Unit, onFilters: () -> Unit,
    titleModifier: Modifier = Modifier,
) {
    var searchOpen by remember { mutableStateOf(false) }
    val focus = remember { FocusRequester() }
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Text(words.text("list"), titleModifier.weight(1f).semantics { heading() }, style = MaterialTheme.typography.titleLarge)
            if (state.access == TalkAccess.AVAILABLE) {
                if (state.canSearch) TalkIconButton(R.drawable.talk_search, words.text("icon.search"),
                    enabled = state.base.rows != null) { searchOpen = true }
                TalkIconButton(R.drawable.talk_filter, words.text("icon.filter"), enabled = state.base.rows != null, onClick = onFilters)
            }
        }
        // Counts of the whole list only: a list missing a team would count short.
        (state.base as? Reading.Complete)?.value?.let { base -> Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            val count = base.agents.size.toLong()
            val waiting = base.agents.count { it.isAwaitingReply }.toLong()
            TalkCount(R.drawable.talk_agent, count, words.count("head.agents", count))
            if (waiting > 0) TalkCount(R.drawable.talk_clock, waiting, words.count("head.waiting", waiting))
            if (state.canReadMarks && base.agents.all { it.unread != null }) {
                val unread = base.agents.sumOf { requireNotNull(it.unread) }
                if (unread > 0) TalkCount(R.drawable.talk_chat, unread, words.count("unread", unread))
            }
        } }
        if (state.canSearch && (searchOpen || state.query.isNotEmpty())) {
            OutlinedTextField(state.query, onQuery, Modifier.fillMaxWidth().focusRequester(focus),
                singleLine = true, shape = RoundedCornerShape(50),
                label = { Text(words.text("searchHint"), style = MaterialTheme.typography.bodySmall) },
                trailingIcon = {
                    TalkIconButton(R.drawable.talk_close, if (state.query.isEmpty()) words.text("icon.close") else words.text("head.removeQuery", "words" to state.query)) {
                        onQuery(""); searchOpen = false
                    }
                })
            LaunchedEffect(searchOpen) { if (searchOpen) focus.requestFocus() }
        }
    }
}
