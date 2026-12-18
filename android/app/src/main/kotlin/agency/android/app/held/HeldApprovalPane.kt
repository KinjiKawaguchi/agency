package agency.android.app.held

import agency.android.app.R
import agency.android.client.held.HeldFields
import agency.android.client.held.HeldNames
import agency.android.client.held.HeldWords
import agency.android.client.held.approvalSentence
import agency.android.client.held.canApprove
import agency.android.inbox.held.HeldApprovalContent
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp

/**
 * What a held change's screen needs to offer its approval: the controller, whether the screen offers it for the change as the list has it ([isOffered]), the change's confirmation in the screen's
 * words as the terms give it ([sentenceOf]; none for what the app cannot say in full), the org's name and what to do when the person goes back.
 */
internal class HeldApprovalUi(
    val controller: HeldApprovalController,
    val isOffered: (HeldFields) -> Boolean,
    val sentenceOf: (HeldFields) -> String?,
    val orgNameOf: (String) -> String,
    val onFinished: () -> Unit,
)

/** The approval of a held change for a screen: offered by the kind and the change's sentence, confirmed by what the terms say (a key's code and custody included). */
internal fun heldApprovalUi(controller: HeldApprovalController, names: HeldNames?, words: HeldWords, orgNameOf: (String) -> String, onFinished: () -> Unit) =
    HeldApprovalUi(controller, { fields -> canApprove(fields, names, words) }, { fields -> approvalSentence(fields, names, words) }, orgNameOf, onFinished)

/** The approval of one held change: the button, then the confirmation sheet, then what it came to, all on the screen of the change. */
@Composable
internal fun HeldApprovalPane(ui: HeldApprovalUi, key: HeldChangeKey) {
    val controller = ui.controller
    val state = controller.state.of(key)
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        when (state) {
            HeldApprovalState.Idle, is HeldApprovalState.Confirming -> AskButton { controller.ask(key, ui.orgNameOf(key.org), ui.sentenceOf) }
            is HeldApprovalState.Reading -> CircularProgressIndicator()
            is HeldApprovalState.Sending -> Text(stringResource(R.string.held_approval_sending))
            is HeldApprovalState.Done -> Text(stringResource(R.string.held_approval_done, state.version))
            is HeldApprovalState.NothingSent -> {
                Text(stringResource(R.string.held_approval_nothing_sent))
                AskButton(R.string.held_approval_retry) { controller.ask(key, ui.orgNameOf(key.org), ui.sentenceOf) }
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

/** The confirmation sheet: its content is the inbox module's, the words are the app's. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun HeldApprovalSheet(sentence: String, onApprove: () -> Unit, onCancel: () -> Unit) {
    ModalBottomSheet(onDismissRequest = onCancel, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        HeldApprovalContent(
            title = stringResource(R.string.held_approval_title), sentence = sentence, note = stringResource(R.string.held_approval_note),
            approve = stringResource(R.string.held_approval_action), cancel = stringResource(R.string.held_approval_cancel), onApprove = onApprove, onCancel = onCancel,
        )
    }
}
