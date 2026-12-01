package agency.android.inbox

import agency.android.client.inbox.*
import agency.android.inbox.item.*
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.*
import androidx.compose.ui.tooling.preview.Preview
import com.android.tools.screenshot.PreviewTest

internal fun sampleItem(posts: Int = 0): RequestItem {
    val item = sample().requestItem(RequestKey("acme", "app", "r-1"))!!
    return item.copy(request = item.request.copy(kind = "proposal", title = "更新を公開しますか？",
        context = "公開前の確認が終わりました。新しい表示では、返信を待つリクエストをまとめて読めます。",
        options = listOf(RequestOption("go", "公開する", true, "確認した内容で公開します。"),
            RequestOption("wait", "もう一度確認する", false)),
        thread = List(posts) { index -> Post(if (index % 3 == 0) "release-seat" else "lead",
            "${index + 1}: 小さい画面でも、内容を最後まで読めることを確認しました。", "2026-12-01T00:00:00Z",
            by = if (index % 3 == 0) item.accountId else null, choice = if (index % 3 == 0) "go" else null) },
        document = "公開する内容と確認の記録。\n".repeat(20)))
}

@Composable
private fun ShowItem(item: RequestItem = sampleItem(), start: Int = 0, picked: String? = null) {
    var draft by remember { mutableStateOf(ItemDraft(item.key, choice = picked)) }
    InboxTheme {
        ItemContent(item, draft, true, { draft = it }, {}, {}, {}, {}, listState = rememberLazyListState(start))
    }
}

@PreviewTest @PhonePreviews @Composable fun DecideItem() = ShowItem()

@PreviewTest @PhonePreviews @Composable fun QuestionItem() {
    val item = sampleItem()
    ShowItem(item.copy(request = item.request.copy(kind = "question", title = "どちらを先に確認しますか？")), picked = "go")
}

@PreviewTest @PhonePreviews @Composable fun LongItemFeed() = ShowItem(sampleItem(posts = 40).copy(viewer = null), start = 3)

@PreviewTest @PhonePreviews @Composable fun FirstExplanation() {
    val item = sampleItem(posts = 40)
    ShowItem(item.copy(request = item.request.copy(context = "最初の説明です。公開する内容と、その確認について書きます。\n".repeat(20))), start = 10)
}

@PreviewTest @Preview(name = "wide-item", widthDp = 720, heightDp = 900, locale = "en")
@Composable fun WideItemContent() = ShowItem(picked = "go")

@PreviewTest @Preview(name = "read-only-item", widthDp = 390, heightDp = 844, locale = "en")
@Composable fun OtherReaderItem() = ShowItem(sampleItem(posts = 2).copy(isMine = false))
