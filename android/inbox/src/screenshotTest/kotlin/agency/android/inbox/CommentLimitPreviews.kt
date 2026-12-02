package agency.android.inbox

import agency.android.inbox.item.*
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import com.android.tools.screenshot.PreviewTest

@Composable
private fun OverLimitComment() {
    val item = sampleItem()
    val draft = ItemDraft(item.key, "go", "確認した内容について、追加でコメントします。".repeat(200))
    InboxTheme {
        ItemContent(item, draft, true, {}, {}, null, {}, {}, listState = rememberLazyListState(1))
    }
}

@PreviewTest @PhonePreviews @Composable fun CommentLimitPhone() = OverLimitComment()
@PreviewTest @WideLayoutPreviews @Composable fun CommentLimitWide() = OverLimitComment()
