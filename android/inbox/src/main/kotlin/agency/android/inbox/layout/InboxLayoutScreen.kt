package agency.android.inbox.layout

import agency.android.inbox.InboxWords
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.SaveableStateHolder
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp

/** The caller owns selection and drafts. The navigation slot meets the item's bottom edge without a gap. */
@Composable
fun InboxLayoutScreen(
    hasSelection: Boolean, list: @Composable (InboxLayout) -> Unit, item: @Composable (InboxLayout) -> Unit,
    modifier: Modifier = Modifier, navigationBar: @Composable () -> Unit = {},
) {
    val panes = rememberSaveableStateHolder()
    BoxWithConstraints(modifier.fillMaxSize()) {
        val layout = InboxLayout.forWidth(maxWidth.value)
        Column(Modifier.fillMaxSize()) {
            InboxPanes(layout, hasSelection, panes, list, item, Modifier.weight(1f).fillMaxWidth())
            navigationBar()
        }
    }
}

@Composable
private fun InboxPanes(layout: InboxLayout, hasSelection: Boolean, panes: SaveableStateHolder,
    list: @Composable (InboxLayout) -> Unit, item: @Composable (InboxLayout) -> Unit, modifier: Modifier) {
    Row(modifier) {
        if (layout.isSplit || !hasSelection) {
            val size = layout.listWidth?.let { Modifier.width(it.dp) } ?: Modifier.weight(1f)
            Box(size.fillMaxHeight().testTag("inbox-list-pane")) {
                panes.SaveableStateProvider("list") { list(layout) }
            }
        }
        if (layout.isSplit) VerticalDivider()
        if (layout.isSplit || hasSelection) {
            Box(Modifier.weight(1f).fillMaxHeight().testTag("inbox-item-pane")) {
                panes.SaveableStateProvider("item") { if (hasSelection) item(layout) else NothingOpen() }
            }
        }
    }
}

@Composable
private fun NothingOpen() {
    val language = LocalConfiguration.current.locales[0].language
    val words = remember(language) { InboxWords.forLanguage(language) }
    Text(words.text("detail.nothingOpen"), Modifier.padding(24.dp), color = MaterialTheme.colorScheme.onSurfaceVariant)
}
