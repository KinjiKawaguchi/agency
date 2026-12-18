package agency.android.inbox.held

import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp

/**
 * What the owner reads before the device's key signs the approval of a held change: the change in the screen's own words from the fields the signing library read, one line of what approving does,
 * and the two buttons. It holds no state and no words of its own; the screen that shows it gives each.
 */
@Composable
fun HeldApprovalContent(
    title: String, sentence: String, note: String, approve: String, cancel: String,
    onApprove: () -> Unit, onCancel: () -> Unit, modifier: Modifier = Modifier,
) {
    Column(modifier.fillMaxWidth().padding(horizontal = 16.dp).padding(bottom = 24.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        Text(title, style = MaterialTheme.typography.titleLarge)
        Text(sentence)
        Text(note, style = MaterialTheme.typography.bodyMedium)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Button(onClick = onApprove) { Text(approve) }
            OutlinedButton(onClick = onCancel) { Text(cancel) }
        }
    }
}
