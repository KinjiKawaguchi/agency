package agency.android.organization.plugins

import agency.android.client.organization.OrganizationChart
import agency.android.client.organization.plugins.*
import agency.android.client.text.shownLabel
import agency.android.organization.OrganizationWords
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

/** 「＋ プラグインを足す」: the plugins that can be attached, one chosen (one attached already cannot be), and the add. The attachment takes the plugin's own defaults. */
@Composable
internal fun AddPluginDialog(chart: OrganizationChart, org: String, unit: String, controls: PluginControls, words: OrganizationWords, onClose: () -> Unit) {
    val actions = controls.actions
    var chosen by remember { mutableStateOf<String?>(null) }
    val unitLabel = chart.units.find { it.id == unit }?.label?.let { shownLabel(it) } ?: unit
    fun isTaken(spec: PluginSpec) = UnitRef(org, unit) in spec.attachedTo || controls.panels.any { it.plugin == spec.id && it.unit == unit }
    LaunchedEffect(actions.outcome) { if (actions.outcome == PluginOutcome.Done) { actions.clear(); onClose() } }
    AlertDialog(
        onDismissRequest = { if (!actions.isWorking) onClose() },
        title = { Text(words.text("plugins.attach.title")) },
        text = {
            Column(Modifier.testTag("plugin-add-sheet"), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(words.text("plugins.attach.scope", "unit" to unitLabel), style = MaterialTheme.typography.bodySmall)
                controls.specs.filter { it.isAttachable }.forEach { spec ->
                    val taken = isTaken(spec)
                    Row(Modifier.fillMaxWidth().selectable(chosen == spec.id, enabled = !taken && !actions.isWorking, role = Role.RadioButton) { chosen = spec.id }
                        .testTag("plugin-choice-${spec.id}"), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        RadioButton(chosen == spec.id, null, enabled = !taken && !actions.isWorking)
                        Column {
                            Text(if (taken) words.text("plugins.attach.taken", "name" to spec.label) else spec.label, fontWeight = FontWeight.Bold)
                            Text(spec.reads, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        }
                    }
                }
                outcomeText(actions.outcome, words.text("plugins.attach.failed"), words)?.let { Text(it, Modifier.testTag("plugin-write-outcome"), color = MaterialTheme.colorScheme.error) }
            }
        },
        confirmButton = {
            TextButton({ chosen?.let { plugin -> actions.run { it.add(plugin, controls.panels) } } }, Modifier.testTag("plugin-add-submit"), enabled = chosen != null && !actions.isWorking) {
                Text(words.text("plugins.attach.submit"))
            }
        },
        dismissButton = { TextButton({ actions.clear(); onClose() }, enabled = !actions.isWorking) { Text(words.text("plugins.attach.cancel")) } },
    )
}

/** 「設定」: how often the plugin is read and whether a broken rule marks the unit in the tree. It is opened on what the attachment held then, and a save is sent only if it still does. */
@Composable
internal fun PluginSettingsDialog(plugin: String, opened: HeldAttachment, controls: PluginControls, words: OrganizationWords, onClose: () -> Unit) {
    val actions = controls.actions
    val first = remember { SettingsDraft(opened) }
    var every by remember { mutableLongStateOf(first.everySeconds) }
    var marks by remember { mutableStateOf(first.marks) }
    LaunchedEffect(actions.outcome) { if (actions.outcome == PluginOutcome.Done) { actions.clear(); onClose() } }
    AlertDialog(
        onDismissRequest = { if (!actions.isWorking) onClose() },
        title = { Text(words.text("plugins.settings.title")) },
        text = {
            Column(Modifier.testTag("plugin-settings-sheet"), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(words.text("plugins.settings.interval"), style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                first.intervals.forEach { seconds ->
                    Row(Modifier.fillMaxWidth().selectable(every == seconds, enabled = !actions.isWorking, role = Role.RadioButton) { every = seconds }
                        .testTag("plugin-interval-$seconds"), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        RadioButton(every == seconds, null, enabled = !actions.isWorking)
                        Text(everySaid(seconds, words))
                    }
                }
                Row(Modifier.fillMaxWidth().toggleable(marks, enabled = !actions.isWorking, role = Role.Checkbox) { marks = it }.testTag("plugin-mark-option"),
                    verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Checkbox(marks, null, enabled = !actions.isWorking)
                    Text(words.text("plugins.settings.mark"))
                }
                outcomeText(actions.outcome, words.text("plugins.settings.failed"), words)?.let { Text(it, Modifier.testTag("plugin-write-outcome"), color = MaterialTheme.colorScheme.error) }
            }
        },
        confirmButton = {
            TextButton({ actions.run { it.save(plugin, SettingsDraft(first.held, every, marks)) } }, Modifier.testTag("plugin-settings-save"), enabled = !actions.isWorking) {
                Text(words.text("plugins.settings.save"))
            }
        },
        dismissButton = { TextButton({ actions.clear(); onClose() }, enabled = !actions.isWorking) { Text(words.text("plugins.attach.cancel")) } },
    )
}
