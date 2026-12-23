package agency.android.settings

import androidx.compose.foundation.layout.*
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.dp

/** An open row: the way back to the list, the row's name and the line it says of itself, then its own screen. Beside the list there is no way back ([onBack] is null). */
@Composable
internal fun SettingsDetail(row: SettingsRow, words: SettingsWords, onBack: (() -> Unit)?, modifier: Modifier = Modifier) {
    val back = words.text("back")
    Column(modifier.fillMaxSize()) {
        if (onBack != null) TextButton(onClick = onBack, Modifier.padding(horizontal = 8.dp).testTag("settings-back")
            .clearAndSetSemantics { contentDescription = back; role = Role.Button; onClick { onBack(); true } }) {
            Text("‹ $back")
        }
        else Spacer(Modifier.height(20.dp))
        Column(Modifier.padding(horizontal = 20.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text(row.title, Modifier.semantics { heading() }, style = MaterialTheme.typography.titleLarge)
            row.about?.let { Text(it, color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium) }
        }
        row.detail(this)
    }
}
