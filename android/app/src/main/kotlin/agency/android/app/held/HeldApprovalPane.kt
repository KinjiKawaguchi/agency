package agency.android.app.held

import agency.android.app.R
import agency.android.client.held.HeldFields
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp

/** What a held change's screen needs to offer its approval: the controller, the change's sentence in the screen's words (none for a change that is not approvable) and what to do when the person goes back. */
internal class HeldApprovalUi(
    val controller: HeldApprovalController,
    val sentenceOf: (HeldFields) -> String?,
    val onFinished: () -> Unit,
)

/** The approval of one held change: the button, then the confirmation sheet, then what it came to, all on the screen of the change. */
@Composable
internal fun HeldApprovalPane(ui: HeldApprovalUi, key: HeldChangeKey) {
    val controller = ui.controller
    val state = controller.state.of(key)
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        when (state) {
            HeldApprovalState.Idle, is HeldApprovalState.Confirming -> AskButton { controller.ask(key, ui.sentenceOf) }
            is HeldApprovalState.Reading -> CircularProgressIndicator()
            is HeldApprovalState.Sending -> Text(stringResource(R.string.held_approval_sending))
            is HeldApprovalState.Done -> Text(stringResource(R.string.held_approval_done, state.version))
            is HeldApprovalState.NothingSent -> {
                Text(stringResource(R.string.held_approval_nothing_sent))
                AskButton(R.string.held_approval_retry) { controller.ask(key, ui.sentenceOf) }
            }
            is HeldApprovalState.Refused ->
                Text(if (state.reason.isBlank()) stringResource(R.string.held_approval_refused_plain) else stringResource(R.string.held_approval_refused, state.reason))
            is HeldApprovalState.NotKnown -> Text(stringResource(R.string.held_approval_not_known))
        }
    }
    (state as? HeldApprovalState.Confirming)?.let { confirming -> HeldApprovalSheet(confirming.sentence, controller::confirm, controller::cancel) }
}

@Composable
private fun AskButton(label: Int = R.string.held_approval_action, onClick: () -> Unit) = Button(onClick = onClick) { Text(stringResource(label)) }

/** The confirmation: the change in the screen's words, one line of what approving does, and the two buttons. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun HeldApprovalSheet(sentence: String, onApprove: () -> Unit, onCancel: () -> Unit) {
    ModalBottomSheet(onDismissRequest = onCancel, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp).padding(bottom = 24.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
            Text(stringResource(R.string.held_approval_title), style = MaterialTheme.typography.titleLarge)
            Text(sentence)
            Text(stringResource(R.string.held_approval_note), style = MaterialTheme.typography.bodyMedium)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Button(onClick = onApprove) { Text(stringResource(R.string.held_approval_action)) }
                OutlinedButton(onClick = onCancel) { Text(stringResource(R.string.held_approval_cancel)) }
            }
        }
    }
}
