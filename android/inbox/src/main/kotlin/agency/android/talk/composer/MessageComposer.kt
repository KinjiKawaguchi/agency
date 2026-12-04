package agency.android.talk.composer

import agency.android.client.text.shownLabel
import agency.android.inbox.LocalInboxWarningColor
import agency.android.inbox.R
import agency.android.talk.TalkIcon
import agency.android.talk.TalkWords
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.key.*
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.unit.dp
import java.text.NumberFormat

/** The host owns the draft and submission. This component has no signer, transport or storage. */
@Composable
fun MessageComposer(state: MessageComposition, onEdit: (String) -> Unit, onSubmit: () -> Unit,
    modifier: Modifier = Modifier, custodyNote: String? = null, onAdd: (() -> Unit)? = null,
    draftSaveFailed: Boolean = false, draftUnreadable: Boolean = false, signInNotice: String? = null,
    fieldEditor: MessageEditor? = null,
) {
    val locale = LocalConfiguration.current.locales[0]
    val words = TalkWords.forLanguage(locale.language)
    val label = shownLabel(state.label)
    val draftNotKept = draftSaveFailed && state.draft.isNotEmpty()
    val draftNotRead = draftUnreadable && state.draft.isEmpty()
    var editor by remember(state.session) { mutableStateOf(TextFieldValue(state.draft)) }
    val field = if (editor.text == state.draft) editor else TextFieldValue(state.draft, TextRange(state.draft.length))
    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
        MessageAvailability(state, words, onAdd, draftNotKept || draftUnreadable, signInNotice)
        OutlinedTextField(field, { editor = it; onEdit(it.text) }, Modifier.fillMaxWidth().testTag("message-field")
            .onPreviewKeyEvent { event ->
                val shortcut = event.key == Key.Enter && (event.isCtrlPressed || event.isMetaPressed)
                if (shortcut && event.type == KeyEventType.KeyDown && field.composition == null && state.canSubmit) onSubmit()
                shortcut
            }, placeholder = { Text(words.text("composer.placeholder", "label" to label)) },
            label = { Text(words.text("composer.field", "label" to label)) },
            minLines = 2, maxLines = 5, shape = RoundedCornerShape(20.dp))
        if (draftNotKept) MessageNote(words.text("composer.draftNotKept"))
        else if (draftNotRead) MessageNote(words.text("composer.draftNotRead"))
        MessageValidation(state.validated, words, NumberFormat.getIntegerInstance(locale))
        if (custodyNote != null) MessageNote(custodyNote)
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.End) {
            if (state.submission != null) Text(words.text("composer.sending"),
                Modifier.weight(1f).semantics { liveRegion = LiveRegionMode.Polite },
                style = MaterialTheme.typography.bodySmall)
            FilledIconButton(onClick = onSubmit, enabled = state.canSubmit,
                modifier = Modifier.size(44.dp).semantics { stateDescription = words.text("composer.sendWith") }) {
                TalkIcon(R.drawable.talk_send, words.text("icon.send"))
            }
        }
    }
}

@Composable
private fun MessageAvailability(state: MessageComposition, words: TalkWords, onAdd: (() -> Unit)?,
    draftNotKept: Boolean, signInNotice: String?,
) {
    val key = when (state.readiness) {
        MessageReadiness.READING -> "composer.loading"
        MessageReadiness.KEPT_UNREADABLE -> "host.unreadable"
        MessageReadiness.NOT_ADDED -> "composer.cannotAdd"
        MessageReadiness.UNAVAILABLE -> "composer.unavailable"
        MessageReadiness.SIGN_IN -> "composer.signIn"
        MessageReadiness.READY -> when (state.problem) {
            MessageProblem.SIGNING -> "composer.signingFailed"
            MessageProblem.KEEPING -> "composer.keepingFailed"
            MessageProblem.SIGN_IN -> "composer.signIn"
            null -> null
        }
    }
    if (key != null) {
        val text = if (key == "composer.signIn" && signInNotice != null) signInNotice else words.text(key)
        MessageNote(if (draftNotKept) text.replace(words.text("composer.draftKeptClaim"), "").replace("  ", " ").trim() else text)
    }
    if (state.readiness == MessageReadiness.NOT_ADDED && onAdd != null)
        TextButton(onClick = onAdd) { Text(words.text("composer.add")) }
}

@Composable
private fun MessageValidation(draft: MessageDraft, words: TalkWords, numbers: NumberFormat) {
    val most = numbers.format(4000)
    if (draft.showCount) Text(words.text("composer.count", "used" to numbers.format(draft.characters), "most" to most),
        style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
    val key = when (draft.problem) {
        MessageDraftProblem.TOO_LONG -> "composer.tooLong"
        MessageDraftProblem.HIDDEN -> "composer.hidden"
        else -> null
    }
    if (key != null) Text(words.text(key, "most" to most),
        Modifier.semantics { liveRegion = LiveRegionMode.Polite }, color = LocalInboxWarningColor.current,
        style = MaterialTheme.typography.bodySmall)
}

@Composable
private fun MessageNote(text: String) = Text(text,
    Modifier.semantics { liveRegion = LiveRegionMode.Polite }, style = MaterialTheme.typography.bodySmall,
    color = MaterialTheme.colorScheme.onSurfaceVariant)
