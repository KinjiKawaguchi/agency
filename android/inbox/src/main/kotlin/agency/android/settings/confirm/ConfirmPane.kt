package agency.android.settings.confirm

import agency.android.settings.SettingsWords
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp

/** What the row says at its end: whether a confirmation comes before a decision is signed (the web's 表示する and 表示しない). */
fun confirmValue(isOn: Boolean, words: SettingsWords): String = words.text(if (isOn) "confirm.on" else "confirm.off")

/**
 * The screen of the confirmation before a decision: the switch, what it does now, and the hint that names the confirmation's own check box by its own words, exactly. The switch is the same
 * value as that box: ticking the box turns it off here, and turning it on here brings the confirmation back.
 */
@Composable
fun ConfirmPane(isOn: Boolean, onChange: (Boolean) -> Unit, words: SettingsWords, modifier: Modifier = Modifier) {
    Column(modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(20.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
        Row(Modifier.fillMaxWidth().testTag("confirm-switch").toggleable(value = isOn, role = Role.Switch, onValueChange = onChange),
            horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
            Text(words.text("confirm.label"), Modifier.weight(1f).padding(end = 12.dp), style = MaterialTheme.typography.bodyLarge)
            Switch(checked = isOn, onCheckedChange = null)
        }
        Text(words.text(if (isOn) "confirm.onNote" else "confirm.offNote"), Modifier.testTag("confirm-note"), style = MaterialTheme.typography.bodyMedium)
        Text(words.text("confirm.hint"), Modifier.testTag("confirm-hint"), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}
