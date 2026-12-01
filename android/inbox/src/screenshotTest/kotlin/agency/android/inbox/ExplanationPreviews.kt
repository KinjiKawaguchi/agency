package agency.android.inbox

import agency.android.client.inbox.*
import agency.android.inbox.item.*
import agency.android.inbox.layout.*
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.*
import com.android.tools.screenshot.PreviewTest
import kotlinx.serialization.json.Json

@Composable
private fun ShowExplanation() {
    val request = remember { Json { ignoreUnknownKeys = true }
        .decodeFromString<Request>(EmbeddedInboxFixtures.request_explanation_sample) }
    val item = sampleItem().let { it.copy(request = request.copy(id = it.key.request), viewer = "owner") }
    val snapshot = sample().let { it.copy(teams = it.teams.map { team ->
        team.copy(view = team.view.copy(requests = listOf(item.request)), mine = listOf(item.request.id))
    }) }
    var ui by remember { mutableStateOf(InboxListState()) }
    var draft by remember { mutableStateOf(ItemDraft(item.key)) }
    InboxTheme {
        InboxLayoutScreen(true, list = { layout ->
            InboxScreen(InboxRead.Ready(snapshot), ui, { ui = it }, {}, {}, showExcerpt = layout.isSplit)
        }, item = { layout ->
            ItemPresentation(item, draft, false, { draft = it }, {}, {}, {}, {}, layout,
                listState = rememberLazyListState(if (layout.hasDecisionColumn) 1 else 2))
        })
    }
}

@PreviewTest @PhonePreviews @Composable fun ExplanationPhone() = ShowExplanation()
@PreviewTest @WideLayoutPreviews @Composable fun ExplanationWide() = ShowExplanation()
@PreviewTest @ThreeColumnPreviews @Composable fun ExplanationThreeColumns() = ShowExplanation()
