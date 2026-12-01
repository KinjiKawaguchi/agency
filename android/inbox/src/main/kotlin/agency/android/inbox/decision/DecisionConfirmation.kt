package agency.android.inbox.decision

import agency.android.client.text.*
import agency.android.inbox.InboxWords
import agency.android.inbox.layout.InboxLayout
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.input.key.*
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.style.LineBreak
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties

/** Confirmation contains only the action's title, destination and selected choice/comment. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun ConfirmDecision(value: DecisionConfirmation, words: InboxWords, layout: InboxLayout,
    onSend: (Boolean) -> Unit, onCancel: () -> Unit) {
    if (layout == InboxLayout.PHONE) {
        ModalBottomSheet(onDismissRequest = onCancel, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
            ConfirmationContent(value, words, onSend, onCancel)
        }
    } else Dialog(onDismissRequest = onCancel, properties = DialogProperties(usePlatformDefaultWidth = false)) {
        Surface(Modifier.widthIn(max = 460.dp).fillMaxWidth().padding(16.dp), shape = MaterialTheme.shapes.extraLarge) {
            ConfirmationContent(value, words, onSend, onCancel)
        }
    }
}

@Composable
internal fun ConfirmationContent(value: DecisionConfirmation, words: InboxWords, onSend: (Boolean) -> Unit, onCancel: () -> Unit) {
    var skip by remember(value) { mutableStateOf(false) }
    val focus = remember { FocusRequester() }
    LaunchedEffect(value) { focus.requestFocus() }
    Column(Modifier.testTag("decision-confirmation").semantics { paneTitle = words.text("confirm.label") }
        .onPreviewKeyEvent { if (it.key == Key.Escape && it.type == KeyEventType.KeyUp) { onCancel(); true } else false }
        .verticalScroll(rememberScrollState()).padding(20.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Text(words.text("confirm.title"), Modifier.semantics { heading() }, style = MaterialTheme.typography.titleMedium)
        Surface(color = MaterialTheme.colorScheme.surfaceContainerHigh, shape = MaterialTheme.shapes.small) {
            Column(Modifier.fillMaxWidth().padding(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(shownLabel(value.item.request.title), style = MaterialTheme.typography.titleSmall)
                Text("${shownLabel(value.item.orgLabel)} / ${shownLabel(value.item.teamLabel)}", style = MaterialTheme.typography.bodySmall)
                val choice = value.item.request.options.firstOrNull { it.key == value.response.choice }
                Text(choice?.let { words.text("confirm.chose", "choice" to shownLabel(it.text)) } ?: words.text("confirm.commentOnly"))
                if (value.response.text.isNotBlank()) Text(words.text("confirm.note", "text" to shownText(value.response.text)), style = MaterialTheme.typography.bodySmall)
            }
        }
        Text(words.text("confirm.hint"), style = MaterialTheme.typography.bodySmall.copy(lineBreak = LineBreak.Heading))
        Row { Checkbox(skip, { skip = it }, Modifier.testTag("skip-confirmation")); Text(words.text("confirm.skip")) }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Button(onClick = { onSend(skip) }, modifier = Modifier.focusRequester(focus).testTag("confirm-send")) { Text(words.text("confirm.send")) }
            TextButton(onClick = onCancel) { Text(words.text("confirm.cancel")) }
        }
    }
}

/** Reusable settings row; the host persists the preference for this scope. */
@Composable
fun DecisionConfirmationSetting(enabled: Boolean, onChange: (Boolean) -> Unit, words: InboxWords, modifier: Modifier = Modifier) {
    Column(modifier, verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(words.text("settings.title"), style = MaterialTheme.typography.titleMedium)
        Row { Checkbox(enabled, onChange, Modifier.testTag("confirm-setting")); Text(words.text("settings.label")) }
        Text(words.text(if (enabled) "settings.onNote" else "settings.offNote"), style = MaterialTheme.typography.bodySmall)
        Text(words.text("settings.hint"), style = MaterialTheme.typography.bodySmall)
    }
}
