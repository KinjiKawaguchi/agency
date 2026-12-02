package agency.android.app.desk

import agency.android.app.R
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp

/** Retrying keeps local data; leaving uses the same pending-decision confirmation as the inbox. */
@Composable
internal fun CredentialRecovery(state: HostState, model: HostModel, interactive: Boolean) {
    Column(Modifier.fillMaxWidth().padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        if (state.disconnecting) {
            Text(stringResource(R.string.disconnecting))
            CircularProgressIndicator()
        } else {
            state.recoveryAddress?.let { Text(it) }
            state.problem?.let { ProblemText(it) }
            if (state.busy) CircularProgressIndicator()
            Button(onClick = model::retryCredential, enabled = !state.busy && interactive,
                modifier = Modifier.testTag("retry-credential")) { Text(stringResource(R.string.read_again)) }
            TextButton(onClick = { model.departure.request() }, enabled = !state.busy && interactive,
                modifier = Modifier.testTag("disconnect-credential")) { Text(stringResource(R.string.disconnect_action)) }
        }
    }
}
