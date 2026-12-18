package agency.android.app.desk

import agency.android.app.R
import agency.android.app.held.HeldApprovalPane
import agency.android.app.held.HeldApprovalUi
import agency.android.app.held.HeldChangeKey
import agency.android.app.held.isFinished
import agency.android.app.held.of
import agency.android.inbox.inboxTime
import agency.android.inbox.InboxEntry
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp

/** The approved root-change detail: it names the change and points to the root key's node. */
@Composable
internal fun RootChangeScreen(entry: InboxEntry, onBack: () -> Unit, approval: HeldApprovalUi? = null) {
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp)) {
        val change = entry.change?.let { HeldChangeKey(it.org, it.id) }
        val goBack = {
            // What the node holds is read again once an approval was sent, so that the list no longer shows a change it signed.
            if (change != null && approval?.controller?.state?.of(change)?.isFinished == true) approval.onFinished()
            approval?.controller?.dismiss()
            onBack()
        }
        TextButton(onClick = goBack) { Text(stringResource(R.string.back_to_inbox)) }
        Text(entry.orgLabel, style = MaterialTheme.typography.labelLarge)
        Text(entry.title, style = MaterialTheme.typography.headlineSmall)
        Text(inboxTime(entry.lastAt), style = MaterialTheme.typography.bodySmall)
        OutlinedCard {
            Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(stringResource(R.string.root_sign_here))
                SelectionContainer { Text("agency root-sign") }
            }
        }
        if (approval != null && change != null && entry.change?.let { approval.sentenceOf(it.fields) } != null) HeldApprovalPane(approval, change)
    }
}
