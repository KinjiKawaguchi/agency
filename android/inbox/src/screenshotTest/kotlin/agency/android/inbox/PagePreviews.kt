package agency.android.inbox

import agency.android.inbox.item.explanation.PageAgain
import agency.android.inbox.item.explanation.PageDrawingView
import agency.android.inbox.item.explanation.PageWords
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.android.tools.screenshot.PreviewTest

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
