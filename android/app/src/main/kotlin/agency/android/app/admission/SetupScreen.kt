package agency.android.app.admission

import agency.android.app.R
import agency.android.app.desk.HostProblem
import agency.android.app.desk.ProblemText
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp

/** The native setup form: title, home address, problem and connect action. */
@Composable
internal fun SetupScreen(busy: Boolean, problem: HostProblem?, onConnect: (String) -> Unit, recovery: (@Composable () -> Unit)? = null,
    filledAddress: String? = null,
) {
    var address by rememberSaveable { mutableStateOf("") }
    LaunchedEffect(filledAddress) { if (filledAddress != null && address.isEmpty()) address = filledAddress }
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        Column(Modifier.widthIn(max = 480.dp).fillMaxWidth().verticalScroll(rememberScrollState()).padding(24.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp)) {
            Text("Agency", style = MaterialTheme.typography.headlineLarge)
            if (recovery != null) { recovery(); return@Column }
            Text(stringResource(R.string.setup_prompt), color = MaterialTheme.colorScheme.onSurfaceVariant)
            OutlinedTextField(address, { address = it }, enabled = !busy, singleLine = true,
                label = { Text(stringResource(R.string.home_address)) },
                modifier = Modifier.fillMaxWidth().testTag("home-address"),
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri, imeAction = ImeAction.Go),
                keyboardActions = KeyboardActions(onGo = { if (!busy && address.isNotBlank()) onConnect(address) }))
            if (problem != null) ProblemText(problem)
            Button(onClick = { onConnect(address) }, enabled = !busy && address.isNotBlank(), modifier = Modifier.testTag("connect")) {
                Text(stringResource(if (busy) R.string.connecting else R.string.connect))
            }
        }
    }
}
