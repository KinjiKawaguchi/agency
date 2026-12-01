package agency.android.inbox.item

import agency.android.inbox.InboxWords
import agency.android.inbox.layout.InboxLayout
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.input.key.*
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties

/** Native modal containers keep focus inside and handle the system back action. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun ItemDecideSheet(layout: InboxLayout, words: InboxWords, onClose: () -> Unit, content: @Composable () -> Unit) {
    if (layout == InboxLayout.PHONE) {
        ModalBottomSheet(onDismissRequest = onClose, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
            ItemSheetContent(words, onClose, content)
        }
    } else {
        Dialog(onDismissRequest = onClose, properties = DialogProperties(usePlatformDefaultWidth = false)) {
            Surface(Modifier.widthIn(max = 460.dp).fillMaxWidth().padding(16.dp), shape = MaterialTheme.shapes.extraLarge) {
                ItemSheetContent(words, onClose, content)
            }
        }
    }
}

@Composable
internal fun ItemSheetContent(words: InboxWords, onClose: () -> Unit, content: @Composable () -> Unit) {
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) { focus.requestFocus() }
    Column(Modifier.testTag("decide-sheet").semantics { paneTitle = words.text("bar.sheet") }
        .onPreviewKeyEvent { event ->
            if (event.key == Key.Escape && event.type == KeyEventType.KeyUp) { onClose(); true } else false
        }.verticalScroll(rememberScrollState()).padding(20.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
            Text(words.text("bar.sheet"), Modifier.semantics { heading() }, style = MaterialTheme.typography.titleMedium)
            TextButton(onClick = onClose, modifier = Modifier.focusRequester(focus).focusProperties { canFocus = true }) {
                Text(words.text("bar.close"))
            }
        }
        content()
    }
}
