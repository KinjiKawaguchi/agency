package agency.android.inbox.item

import agency.android.client.inbox.MAX_DECISION_TEXT
import agency.android.inbox.InboxWords
import agency.android.inbox.LocalInboxWarningColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import java.text.NumberFormat

@Composable
internal fun commentLimitWarning(draft: ItemDraft, words: InboxWords): String? {
    val over = draft.charactersOver
    if (over == 0) return null
    val numbers = NumberFormat.getIntegerInstance(LocalConfiguration.current.locales[0])
    return words.text("box.overLimit", "most" to numbers.format(MAX_DECISION_TEXT), "over" to numbers.format(over))
}

@Composable
internal fun CommentLimitWarning(warning: String) {
    Text(warning, Modifier.testTag("comment-limit").semantics { liveRegion = LiveRegionMode.Polite },
        color = LocalInboxWarningColor.current, style = MaterialTheme.typography.bodySmall)
}
