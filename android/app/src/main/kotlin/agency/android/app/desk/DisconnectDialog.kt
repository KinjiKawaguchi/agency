package agency.android.app.desk

import agency.android.app.R
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.LineBreak

/** Native confirmation, with full-width actions so the destructive verb stays readable on a phone. */
@Composable
internal fun DisconnectDialog(prompt: DisconnectPrompt, onConfirm: () -> Unit, onCancel: () -> Unit) {
    AlertDialog(onDismissRequest = onCancel,
        title = { Text(stringResource(R.string.disconnect_title), style = LocalTextStyle.current.copy(lineBreak = LineBreak.Heading)) },
        text = {
            when (prompt) {
                DisconnectPrompt.Checking -> CircularProgressIndicator()
                is DisconnectPrompt.Confirm -> {
                    val count = prompt.snapshot.count
                    Text(if (count == null) stringResource(R.string.disconnect_unreadable)
                        else pluralStringResource(R.plurals.disconnect_decisions, count, count))
                }
            }
        },
        confirmButton = {
            Column(Modifier.fillMaxWidth()) {
                if (prompt is DisconnectPrompt.Confirm) TextButton(onClick = onConfirm, modifier = Modifier.fillMaxWidth()) {
                    Text(stringResource(R.string.disconnect_confirm), color = MaterialTheme.colorScheme.error)
                }
                TextButton(onClick = onCancel, modifier = Modifier.fillMaxWidth()) { Text(stringResource(R.string.disconnect_cancel)) }
            }
        })
}
