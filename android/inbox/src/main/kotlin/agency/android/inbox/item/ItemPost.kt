package agency.android.inbox.item

import agency.android.client.text.shownText
import agency.android.client.inbox.explanation.Explanation
import agency.android.inbox.item.explanation.ExplanationView
import agency.android.inbox.item.explanation.page.PageNews
import agency.android.inbox.item.places.AboutPlace
import agency.android.client.inbox.places.Place
import agency.android.inbox.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.*
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.unit.dp

/** One post of the thread; [place] is the place of the page it is about, with the heading to show, above its words. */
@Composable
internal fun ItemPost(post: FeedPost, words: InboxWords, document: String? = null, documentOpen: Boolean = false,
    onDocument: () -> Unit = {}, explanation: Explanation? = null, wide: Boolean = false, place: Place? = null, onPageNews: (PageNews) -> Unit = {}) {
    OutlinedCard(Modifier.fillMaxWidth().testTag(if (post.id == 0) "first-explanation" else "post:${post.id}")) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Text(post.author, Modifier.weight(1f), style = MaterialTheme.typography.labelLarge)
                Text(inboxTime(post.at), style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
            post.choice?.let { Text(words.text("thread.chose", "choice" to it), style = MaterialTheme.typography.labelLarge) }
            place?.let { AboutPlace(it, words) }
            SelectionContainer {
                if (explanation != null) ExplanationView(explanation, post.author, words, wide, onPageNews)
                else if (post.text.isNotEmpty()) Text(post.text, style = MaterialTheme.typography.bodyMedium)
            }
            if (!document.isNullOrEmpty()) ItemDocument(document, documentOpen, words, onDocument)
        }
    }
}

@Composable
private fun ItemDocument(document: String, open: Boolean, words: InboxWords, onClick: () -> Unit) {
    TextButton(onClick, Modifier.testTag("read-document").semantics { toggleableState = ToggleableState(open) }) {
        Text(words.text("thread.readDocument", "characters" to document.codePointCount(0, document.length)))
    }
    if (open) SelectionContainer { Text(shownText(document), Modifier.testTag("document"), style = MaterialTheme.typography.bodyMedium) }
}
