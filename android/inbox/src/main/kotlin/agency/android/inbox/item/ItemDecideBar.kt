package agency.android.inbox.item

import agency.android.inbox.InboxWords
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.*
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp

/** Lives outside the posts' scroll area, against the host's navigation bar. */
@Composable
internal fun ItemDecideBar(item: RequestItem, draft: ItemDraft, canSend: Boolean, words: InboxWords,
    onRespond: (ItemResponse) -> Unit, onOpen: (FocusRequester) -> Unit) {
    val actions = ItemActions(item, draft, words)
    Surface(shadowElevation = 6.dp) {
        Column(Modifier.testTag("decide-bar").semantics { contentDescription = words.text("bar.label") }) {
            HorizontalDivider()
            BarButtons(actions, canSend, words, onRespond, onOpen)
        }
    }
}

@Composable
private fun BarButtons(actions: ItemActions, canSend: Boolean, words: InboxWords,
    onRespond: (ItemResponse) -> Unit, onOpen: (FocusRequester) -> Unit) {
    val primaryFocus = remember { FocusRequester() }
    val commentFocus = remember { FocusRequester() }
    Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 10.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Button(onClick = { if (actions.primary == null) onOpen(primaryFocus) else if (canSend) onRespond(actions.primary) },
            enabled = actions.primary == null || canSend, modifier = Modifier.weight(1f).testTag("bar-primary")
                .focusRequester(primaryFocus).focusProperties { canFocus = true },
            colors = ButtonDefaults.buttonColors(containerColor = MaterialTheme.colorScheme.tertiary)) {
            Text(if (actions.primary == null) actions.openLabel else actions.primaryLabel,
                maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        if (actions.primary != null && actions.hasComment) {
            OutlinedButton(onClick = { onOpen(commentFocus) }, modifier = Modifier.testTag("bar-comment")
                .focusRequester(commentFocus).focusProperties { canFocus = true }) {
                Text(words.text("bar.comment"), maxLines = 1)
            }
        }
    }
}
