package agency.android.inbox

import agency.android.client.reading.Reading

import agency.android.client.inbox.*
import agency.android.inbox.item.*
import agency.android.inbox.layout.*
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.*
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp
import com.android.tools.screenshot.PreviewTest
import kotlinx.serialization.json.Json

@Composable
private fun ShowExplanation(offsetDp: Int = 0) {
    val request = remember { Json { ignoreUnknownKeys = true }
        .decodeFromString<Request>(EmbeddedInboxFixtures.request_explanation_sample) }
    val item = sampleItem().let { it.copy(request = request.copy(id = it.key.request), viewer = "owner") }
    val snapshot = sample().let { it.copy(teams = it.teams.map { team ->
        team.copy(view = team.view.copy(requests = listOf(item.request)), mine = listOf(item.request.id))
    }) }
    var ui by remember { mutableStateOf(InboxListState()) }
    var draft by remember { mutableStateOf(ItemDraft(item.key)) }
    val offset = with(LocalDensity.current) { offsetDp.dp.roundToPx() }
    InboxTheme {
        InboxLayoutScreen(true, list = { layout ->
            InboxScreen(Reading.Complete(snapshot), ui, { ui = it }, {}, {}, showExcerpt = layout.isSplit)
        }, item = { layout ->
            ItemPresentation(item, draft, false, { draft = it }, {}, {}, {}, {}, layout,
                listState = rememberLazyListState(if (layout.hasDecisionColumn) 1 else 2, offset))
        })
    }
}

@PreviewTest @PhonePreviews @Composable fun ExplanationPhone() = ShowExplanation()
@PreviewTest @PhonePreviews @Composable fun ExplanationPhoneParts() = ShowExplanation(560)
@PreviewTest @PhonePreviews @Composable fun ExplanationPhoneEnd() = ShowExplanation(1000)
@PreviewTest @WideLayoutPreviews @Composable fun ExplanationWide() = ShowExplanation()
@PreviewTest @ThreeColumnPreviews @Composable fun ExplanationThreeColumns() = ShowExplanation()
