package agency.android.app.enrollment

import agency.android.app.R
import agency.android.app.desk.*
import agency.android.client.inbox.Org
import agency.android.client.pairing.PairingStatus
import agency.android.client.reading.Reading
import agency.android.client.text.shownLabel
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp

/** Enrollment appears above the inbox, using the native pairing card's states. */
@Composable
internal fun PairingCard(read: EnrollmentRead?, orgs: List<Org>, org: String?, busy: Boolean,
    onOrg: (String) -> Unit, onRequest: (String) -> Unit, onRefresh: () -> Unit) {
    if (read == null) return
    val label = stringResource(R.string.device_label)
    OutlinedCard(Modifier.fillMaxWidth().padding(horizontal = 16.dp).testTag("pairing-card")) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            OrgChoice(orgs, org, busy, onOrg)
            when (read) {
                Reading.Loading -> Text(stringResource(R.string.pairing_checking))
                is Reading.Unreadable -> {
                    ProblemText(read.hostProblem ?: HostProblem.CONNECTION)
                    TextButton(onClick = onRefresh, enabled = !busy) { Text(stringResource(R.string.read_again)) }
                }
                is Reading.Complete -> PairingStatusText(read.value, busy, { onRequest(label) }, onRefresh)
                // A pairing has no parts, so no read of it is partial.
                is Reading.Partial -> Unit
            }
        }
    }
}

@Composable
private fun PairingStatusText(status: PairingStatus, busy: Boolean, onRequest: () -> Unit, onRefresh: () -> Unit) {
    when (status) {
        PairingStatus.NotRequested -> {
            Text(stringResource(R.string.pairing_prompt))
            TextButton(onClick = onRequest, enabled = !busy, modifier = Modifier.testTag("add-device")) {
                Text(stringResource(R.string.add_device))
            }
        }
        is PairingStatus.Waiting -> {
            Text(stringResource(R.string.pairing_waiting))
            Text(status.code, style = MaterialTheme.typography.headlineSmall, modifier = Modifier.testTag("pairing-code"))
            Text(stringResource(R.string.pairing_compare))
            TextButton(onClick = onRefresh, enabled = !busy) { Text(stringResource(R.string.read_again)) }
        }
        is PairingStatus.Ready -> Text(stringResource(R.string.pairing_ready))
    }
}

@Composable
private fun OrgChoice(orgs: List<Org>, selected: String?, busy: Boolean, onOrg: (String) -> Unit) {
    val org = orgs.firstOrNull { it.id == selected } ?: return
    var open by remember { mutableStateOf(false) }
    if (orgs.size == 1) {
        Text(shownLabel(org.label), style = MaterialTheme.typography.titleSmall)
    } else Box {
        TextButton(onClick = { open = true }, enabled = !busy) { Text(shownLabel(org.label) + " ▾") }
        DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
            orgs.forEach { candidate ->
                DropdownMenuItem(text = { Text(shownLabel(candidate.label)) }, onClick = { open = false; onOrg(candidate.id) })
            }
        }
    }
}
