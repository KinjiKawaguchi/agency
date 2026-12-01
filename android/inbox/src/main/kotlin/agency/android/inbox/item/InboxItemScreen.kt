package agency.android.inbox.item

import agency.android.inbox.InboxWords
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch

/** The host owns drafts and confirmation/sending. canSend includes its device and explanation checks. */
@Composable
fun InboxItemScreen(item: RequestItem, draft: ItemDraft, canSend: Boolean, onDraftChange: (ItemDraft) -> Unit,
    onRespond: (ItemResponse) -> Unit, onBack: () -> Unit, onTeam: () -> Unit, onRetry: () -> Unit, modifier: Modifier = Modifier) {
    key(item.key) {
        ItemContent(item, draft.forItem(item), canSend, onDraftChange, onRespond, onBack, onTeam, onRetry, modifier)
    }
}

@Composable
internal fun ItemContent(item: RequestItem, draft: ItemDraft, canSend: Boolean, onDraftChange: (ItemDraft) -> Unit,
    onRespond: (ItemResponse) -> Unit, onBack: () -> Unit, onTeam: () -> Unit, onRetry: () -> Unit, modifier: Modifier = Modifier,
    listState: LazyListState = rememberLazyListState()) {
    val language = LocalConfiguration.current.locales[0].language
    val words = remember(language) { InboxWords.forLanguage(language) }
    var expanded by rememberSaveable { mutableStateOf(false) }
    var documentOpen by rememberSaveable { mutableStateOf(false) }
    val feed = remember(item, expanded, words) { PostFeed(item, expanded, words) }
    val scope = rememberCoroutineScope()
    LazyColumn(modifier.fillMaxSize().testTag("item-scroll"), state = listState,
        contentPadding = PaddingValues(16.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        item(key = "title") { ItemHeader(item, words, onBack, onTeam, onRetry) }
        item(key = "decide") { ItemDecideBox(item, draft, canSend, words, onDraftChange, onRespond) }
        if (feed.hasOlder) item(key = "jump") {
            TextButton(onClick = { scope.launch { listState.animateScrollToItem(feed.firstIndex) } },
                modifier = Modifier.testTag("jump-to-first")) { Text(words.text("thread.jumpToFirst")) }
        }
        items(feed.shown, key = { "post:${it.id}" }) { post -> ItemPost(post, words) }
        if (feed.hasOlder) item(key = "fold") {
            TextButton(onClick = { expanded = !expanded }, modifier = Modifier.testTag("fold-posts")) {
                Text(if (expanded) words.text("thread.foldOlder") else words.text("thread.showOlder", "count" to feed.hidden))
            }
        }
        item(key = "first") { ItemPost(feed.first, words, item.request.document, documentOpen, { documentOpen = !documentOpen }) }
    }
}
