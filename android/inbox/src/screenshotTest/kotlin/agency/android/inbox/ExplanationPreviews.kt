package agency.android.inbox

import agency.android.client.inbox.*
import agency.android.inbox.item.*
import agency.android.inbox.item.explanation.PageAgain
import agency.android.inbox.item.explanation.PageDrawingView
import agency.android.inbox.item.explanation.PageWords
import agency.android.inbox.layout.*
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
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
            InboxScreen(inboxReading(snapshot), ui, { ui = it }, {}, {}, showExcerpt = layout.isSplit)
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

// A request's page in its frame, in each step the screen shows (the page itself is drawn by another process and is not in a preview): drawing, ended and refused.

private const val FALLBACK = "今週の件数のグラフです。承認待ちは先週より2件増えて、14件になりました。"

@Composable
private fun PageStep(content: @Composable (InboxWords) -> Unit) {
    val words = InboxWords.forLanguage("ja")
    InboxTheme { Column(Modifier.padding(16.dp)) { content(words) } }
}

@PreviewTest @PhonePreviews @Composable fun PageDrawingPhone() = PageStep { words ->
    PageDrawingView(words.text("explanation.page", "author" to "Alex"), words, wide = false, isDrawn = false)
}

@PreviewTest @PhonePreviews @Composable fun PageEndedPhone() = PageStep { words ->
    PageWords(words.text("explanation.page", "author" to "Alex"), words.text("explanation.pageSlow"), FALLBACK, PageAgain(words, 0L, { 10_000L }) {})
}

@PreviewTest @PhonePreviews @Composable fun PageRefusedPhone() = PageStep { words ->
    PageWords(words.text("explanation.page", "author" to "Alex"), words.text("explanation.pageNotDrawn"), FALLBACK, null)
}
