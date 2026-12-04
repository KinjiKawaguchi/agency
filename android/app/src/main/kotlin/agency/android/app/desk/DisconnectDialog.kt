package agency.android.app.desk

import agency.android.app.R
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.LineBreak
import androidx.compose.ui.unit.dp

/** Native confirmation, with full-width actions so the destructive verb stays readable on a phone. */
@Composable
internal fun DisconnectDialog(prompt: DisconnectPrompt, onConfirm: () -> Unit, onCancel: () -> Unit) {
    AlertDialog(onDismissRequest = onCancel,
        title = { Text(stringResource(R.string.disconnect_title), style = LocalTextStyle.current.copy(lineBreak = LineBreak.Heading)) },
        text = {
            when (prompt) {
                DisconnectPrompt.Checking -> CircularProgressIndicator()
                is DisconnectPrompt.Confirm -> key(prompt.snapshot) { DisconnectConsequences(prompt.snapshot) }
            }
        },
        confirmButton = {
            Column(Modifier.fillMaxWidth()) {
                if (prompt is DisconnectPrompt.Confirm) TextButton(onClick = onConfirm, modifier = Modifier.fillMaxWidth()) {
                    Text(stringResource(disconnectAction(prompt.snapshot)), color = MaterialTheme.colorScheme.error)
                }
                TextButton(onClick = onCancel, modifier = Modifier.fillMaxWidth()) { Text(stringResource(R.string.disconnect_cancel)) }
            }
        })
}

@Composable
private fun DisconnectConsequences(snapshot: DisconnectSnapshot) {
    Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        if (snapshot.losesDecisions) {
            val count = snapshot.count
            Text(if (count == null) stringResource(R.string.disconnect_unreadable)
                else pluralStringResource(R.plurals.disconnect_decisions, count, count))
        }
        if (snapshot.losesMessages) {
            val count = snapshot.messageCount
            Text(if (count == null) stringResource(R.string.disconnect_messages_unreadable)
                else pluralStringResource(R.plurals.disconnect_messages, count, count))
        }
        if (snapshot.losesDrafts) Text(stringResource(R.string.disconnect_drafts))
    }
}

private fun disconnectAction(snapshot: DisconnectSnapshot): Int = with(snapshot) {
    when {
        losesDecisions && losesMessages && losesDrafts -> R.string.disconnect_all_confirm
        losesDecisions && losesMessages -> R.string.disconnect_decisions_messages_confirm
        losesDecisions && losesDrafts -> R.string.disconnect_decisions_drafts_confirm
        losesMessages && losesDrafts -> R.string.disconnect_messages_drafts_confirm
        losesDecisions -> R.string.disconnect_confirm
        losesMessages -> R.string.disconnect_messages_confirm
        losesDrafts -> R.string.disconnect_drafts_confirm
        else -> R.string.change_node
    }
}
