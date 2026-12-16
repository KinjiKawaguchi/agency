package agency.android.inbox.item

import agency.android.inbox.InboxWords
import agency.android.client.inbox.explanation.readExplanation
import agency.android.inbox.item.explanation.page.PageNews
import agency.android.inbox.item.places.PageReport
import agency.android.inbox.item.places.PlacesCommentsView
import agency.android.inbox.item.places.commentsByPlace
import agency.android.inbox.item.places.shownPlace
import agency.android.inbox.layout.InboxLayout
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
    onRespond: (ItemResponse) -> Unit, onBack: () -> Unit, onTeam: () -> Unit, onRetry: () -> Unit, modifier: Modifier = Modifier,
    layout: InboxLayout = InboxLayout.PHONE, afterHeader: @Composable () -> Unit = {}) {
    key(item.key) {
        ItemPresentation(item, draft.forItem(item), canSend, onDraftChange, onRespond, onBack, onTeam, onRetry, layout, modifier, afterHeader = afterHeader)
    }
}

@Composable
internal fun ItemContent(item: RequestItem, draft: ItemDraft, canSend: Boolean, onDraftChange: (ItemDraft) -> Unit,
    onRespond: (ItemResponse) -> Unit, onBack: (() -> Unit)?, onTeam: () -> Unit, onRetry: () -> Unit, modifier: Modifier = Modifier,
    listState: LazyListState = rememberLazyListState(), hasInlineDecision: Boolean = true, wide: Boolean = false, afterHeader: @Composable () -> Unit = {},
    report: PageReport = PageReport(), onPageNews: (PageNews) -> Unit = {}) {
    val language = LocalConfiguration.current.locales[0].language
    val words = remember(language) { InboxWords.forLanguage(language) }
    var expanded by rememberSaveable { mutableStateOf(false) }
    var documentOpen by rememberSaveable { mutableStateOf(false) }
    val feed = remember(item, expanded, words) { PostFeed(item, expanded, words) }
    val placeComments = remember(feed, report) { report.commentsByPlace(feed.all.asReversed(), FeedPost::place) }
    val explanation = remember(item.request.explanation, item.request.context) {
        readExplanation(item.request.explanation, item.request.context)
    }
    val scope = rememberCoroutineScope()
    val firstIndex = 1 + (if (hasInlineDecision) 1 else 0) + feed.shown.size + (if (feed.hasOlder) 2 else 0)
    LazyColumn(modifier.fillMaxSize().testTag("item-scroll"), state = listState,
        contentPadding = PaddingValues(16.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        item(key = "title") {
            Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
                ItemHeader(item, words, onBack, onTeam, onRetry)
                afterHeader()
            }
        }
        if (hasInlineDecision) item(key = "decide") { ItemDecideBox(item, draft, canSend, words, onDraftChange, onRespond, report) }
        if (feed.hasOlder) item(key = "jump") {
            TextButton(onClick = { scope.launch { listState.animateScrollToItem(firstIndex) } },
                modifier = Modifier.testTag("jump-to-first")) { Text(words.text("thread.jumpToFirst")) }
        }
        items(feed.shown, key = { "post:${it.id}" }) { post -> ItemPost(post, words, place = post.place?.let(report::shownPlace)) }
        if (feed.hasOlder) item(key = "fold") {
            TextButton(onClick = { expanded = !expanded }, modifier = Modifier.testTag("fold-posts")) {
                Text(if (expanded) words.text("thread.foldOlder") else words.text("thread.showOlder", "count" to feed.hidden))
            }
        }
        item(key = "first") {
            ItemPost(feed.first, words, item.request.document, documentOpen, { documentOpen = !documentOpen }, explanation, wide, onPageNews = onPageNews)
        }
        // The comments on the page's places, under the page: for a request with a page, or one whose thread already names a place.
        if (explanation?.page != null || placeComments.isNotEmpty()) item(key = "places") { PlacesCommentsView(placeComments, words) }
    }
}
