package agency.android.inbox.item

import agency.android.inbox.InboxWords
import agency.android.inbox.layout.InboxLayout
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.VerticalDivider
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp

@Composable
internal fun ItemPresentation(item: RequestItem, draft: ItemDraft, canSend: Boolean, onDraftChange: (ItemDraft) -> Unit,
    onRespond: (ItemResponse) -> Unit, onBack: () -> Unit, onTeam: () -> Unit, onRetry: () -> Unit,
    layout: InboxLayout, modifier: Modifier = Modifier, listState: LazyListState = rememberLazyListState(), beforeExplanation: @Composable () -> Unit = {}) {
    val language = LocalConfiguration.current.locales[0].language
    val words = remember(language) { InboxWords.forLanguage(language) }
    var isSheetOpen by remember { mutableStateOf(false) }
    var opener by remember { mutableStateOf<FocusRequester?>(null) }
    val isBoxVisible by remember(listState) { derivedStateOf { listState.isDecisionBoxVisible() } }
    val hasBar = !layout.hasDecisionColumn && item.canAnswer && !isBoxVisible
    LaunchedEffect(layout.hasDecisionColumn, item.canAnswer) {
        if (layout.hasDecisionColumn || !item.canAnswer) isSheetOpen = false
    }
    LaunchedEffect(isSheetOpen) { if (!isSheetOpen && hasBar) opener?.requestFocus() }
    Row(modifier.fillMaxSize()) {
        Column(Modifier.weight(1f)) {
            ItemContent(item, draft, canSend, onDraftChange, onRespond, if (layout.isSplit) null else onBack,
                onTeam, onRetry, Modifier.weight(1f), listState, hasInlineDecision = !layout.hasDecisionColumn, wide = layout.isSplit, beforeExplanation = beforeExplanation)
            if (hasBar) {
                ItemDecideBar(item, draft, canSend, words, onRespond) { opener = it; isSheetOpen = true }
            }
        }
        if (layout.hasDecisionColumn) {
            VerticalDivider()
            Column(Modifier.width(InboxLayout.decisionWidth.dp).fillMaxHeight().testTag("decision-column")
                .verticalScroll(rememberScrollState()).padding(16.dp)) {
                ItemDecideBox(item, draft, canSend, words, onDraftChange, onRespond)
            }
        }
    }
    if (isSheetOpen && item.canAnswer && !layout.hasDecisionColumn) {
        ItemDecideSheet(layout, words, { isSheetOpen = false }) {
            ItemDecideBox(item, draft, canSend, words, onDraftChange) { response ->
                isSheetOpen = false
                onRespond(response)
            }
        }
    }
}

/** Match the web: half of the box must be visible; a sliver at the edge is insufficient. */
private fun LazyListState.isDecisionBoxVisible(): Boolean {
    val info = layoutInfo
    // A restored position below the inline box already needs the bar before the first measure.
    if (info.visibleItemsInfo.isEmpty()) return firstVisibleItemIndex <= 1
    val box = info.visibleItemsInfo.firstOrNull { it.key == "decide" } ?: return false
    val visible = minOf(box.offset + box.size, info.viewportEndOffset) - maxOf(box.offset, info.viewportStartOffset)
    return visible >= box.size / 2f
}
