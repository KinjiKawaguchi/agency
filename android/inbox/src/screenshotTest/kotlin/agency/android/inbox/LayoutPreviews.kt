package agency.android.inbox

import agency.android.client.reading.Reading

import android.content.res.Configuration
import agency.android.inbox.item.*
import agency.android.inbox.layout.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.Surface
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import com.android.tools.screenshot.PreviewTest

@Preview(name = "wide-light", widthDp = 900, heightDp = 900, locale = "ja", uiMode = Configuration.UI_MODE_NIGHT_NO)
@Preview(name = "wide-dark", widthDp = 900, heightDp = 900, locale = "ja", uiMode = Configuration.UI_MODE_NIGHT_YES)
annotation class WideLayoutPreviews

@Preview(name = "three-light", widthDp = 1400, heightDp = 900, locale = "ja", uiMode = Configuration.UI_MODE_NIGHT_NO)
@Preview(name = "three-dark", widthDp = 1400, heightDp = 900, locale = "ja", uiMode = Configuration.UI_MODE_NIGHT_YES)
annotation class ThreeColumnPreviews

@Composable
private fun ShowLayout(start: Int = 0, picked: String? = null, selected: Boolean = true) {
    val item = sampleItem(40)
    val snapshot = sample().let { source -> source.copy(teams = source.teams.map { team ->
        team.copy(view = team.view.copy(requests = listOf(item.request)), mine = listOf(item.request.id))
    }) }
    var isSelected by remember { mutableStateOf(selected) }
    var ui by remember { mutableStateOf(InboxListState(selected = if (selected) "request:acme:app:r-1" else null)) }
    var draft by remember { mutableStateOf(ItemDraft(item.key, choice = picked)) }
    InboxTheme {
        InboxLayoutScreen(isSelected, list = { layout ->
            InboxScreen(Reading.Complete(snapshot), ui, { ui = it }, {}, { isSelected = true }, showExcerpt = layout.isSplit)
        }, item = { layout ->
            ItemPresentation(item, draft, true, { draft = it }, {}, { isSelected = false }, {}, {}, layout,
                listState = rememberLazyListState(start))
        })
    }
}

@PreviewTest @PhonePreviews @Composable fun PhoneLayoutList() = ShowLayout(selected = false)
@PreviewTest @PhonePreviews @Composable fun PhoneLayoutBar() = ShowLayout(start = 3)
@PreviewTest @PhonePreviews @Composable fun PhoneLayoutPickedBar() = ShowLayout(start = 3, picked = "go")
@PreviewTest @WideLayoutPreviews @Composable fun WideLayout() = ShowLayout()
@PreviewTest @WideLayoutPreviews @Composable fun WideLayoutBar() = ShowLayout(start = 3, picked = "go")
@PreviewTest @ThreeColumnPreviews @Composable fun ThreeColumnLayout() = ShowLayout()
@PreviewTest @ThreeColumnPreviews @Composable fun ThreeColumnReading() = ShowLayout(start = 2, picked = "go")

@PreviewTest @Preview(name = "split-boundary", widthDp = 720, heightDp = 900, locale = "en")
@Composable fun SplitBoundary() = ShowLayout(start = 3)

@PreviewTest @Preview(name = "decision-modal", widthDp = 460, heightDp = 740, locale = "ja")
@Composable fun DecisionModalContent() {
    val item = sampleItem()
    InboxTheme { Surface(Modifier.width(460.dp)) {
        ItemSheetContent(InboxWords.forLanguage("ja"), {}) {
            ItemDecideBox(item, ItemDraft(item.key, choice = "go", text = "公開前にもう一つ確認します。"), true,
                InboxWords.forLanguage("ja"), {}, {})
        }
    } }
}
