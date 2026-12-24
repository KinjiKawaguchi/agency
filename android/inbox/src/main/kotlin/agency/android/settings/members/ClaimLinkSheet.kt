package agency.android.settings.members

import agency.android.client.organization.claims.ClaimLink
import agency.android.client.organization.claims.ClaimWrite
import agency.android.settings.SettingsWords
import android.content.ClipData
import android.content.ClipDescription
import android.os.PersistableBundle
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalClipboard
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.platform.toClipEntry
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch

/**
 * The sheet that makes one seat's claim link: the address, then the link to copy. The link is a secret the node answers once, so it is kept only while the sheet is open and is never
 * saved with the screen's state.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun ClaimLinkSheet(seatLabel: String, words: SettingsWords, make: suspend (email: String) -> ClaimWrite<ClaimLink>, onClose: () -> Unit) {
    var email by remember { mutableStateOf("") }
    var came by remember { mutableStateOf<ClaimWrite<ClaimLink>?>(null) }
    var isSending by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val clipboard = LocalClipboard.current
    ModalBottomSheet(onDismissRequest = onClose, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        ClaimLinkForm(
            seatLabel, email, came, isSending, words,
            onEmail = { email = it; came = null },
            onMake = { isSending = true; came = null; scope.launch { came = make(email.trim()); isSending = false } },
            onCopy = { link -> scope.launch { clipboard.setClipEntry(secretClip(link).toClipEntry()) } },
        )
    }
}

/** What the sheet shows: the address and its button until a link is made, then the link and its copy. */
@Composable
internal fun ClaimLinkForm(
    seatLabel: String, email: String, came: ClaimWrite<ClaimLink>?, isSending: Boolean, words: SettingsWords,
    onEmail: (String) -> Unit, onMake: () -> Unit, onCopy: (String) -> Unit,
) {
    Column(Modifier.fillMaxWidth().imePadding().padding(start = 20.dp, end = 20.dp, bottom = 32.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Text(seatLabel, style = MaterialTheme.typography.titleMedium)
        val made = (came as? ClaimWrite.Done)?.value
        if (made == null) {
            OutlinedTextField(email, onEmail, Modifier.fillMaxWidth().testTag("claim-link-email"), enabled = !isSending, singleLine = true,
                label = { Text(words.text("members.link.email")) }, keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Email))
            came?.let(::failureKey)?.let {
                Text(words.text(it), Modifier.testTag("claim-link-failure").semantics { liveRegion = LiveRegionMode.Polite },
                    color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodyMedium)
            }
            Button(onMake, Modifier.fillMaxWidth().testTag("claim-link-make"), enabled = !isSending && email.isNotBlank()) { Text(words.text("members.link.make")) }
        } else {
            SelectionContainer { Text(made.link, Modifier.testTag("claim-link-text"), fontFamily = FontFamily.Monospace, style = MaterialTheme.typography.bodyMedium) }
            if (made.isLocalOnly) Text(words.text("members.link.localOnly"), style = MaterialTheme.typography.bodyMedium)
            Button({ onCopy(made.link) }, Modifier.fillMaxWidth().testTag("claim-link-copy")) { Text(words.text("members.link.copy")) }
        }
    }
}

/** The words of an answer that made no link: the node's refusal of the address by its code, and otherwise that it could not be made. None when no answer came: the node may have made it. */
internal fun failureKey(came: ClaimWrite<*>): String? = when {
    came is ClaimWrite.NotKnown -> null
    else -> when ((came as? ClaimWrite.Refused)?.code) {
        "claimEmailIsOwner" -> "members.link.emailIsOwner"
        "claimEmailIsGuest" -> "members.link.emailIsGuest"
        "invalid" -> "members.link.emailInvalid"
        else -> "members.link.failed"
    }
}

/** The link as a clip the system does not show in its copy preview. */
private fun secretClip(link: String): ClipData = ClipData.newPlainText("", link).apply {
    description.extras = PersistableBundle().apply { putBoolean(ClipDescription.EXTRA_IS_SENSITIVE, true) }
}
