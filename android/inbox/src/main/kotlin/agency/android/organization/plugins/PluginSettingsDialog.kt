package agency.android.organization.plugins

import agency.android.client.organization.plugins.*
import agency.android.organization.OrganizationWords
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag

/**
 * 「設定」: how often the plugin is read, the limits of its rules, and what a broken rule does. It is opened on what the attachment held then, and a save is sent only if it still does.
 * A save is not offered while a limit typed is one the node would not take.
 */
@Composable
internal fun PluginSettingsDialog(plugin: String, opened: HeldAttachment, rules: List<PanelRule>, controls: PluginControls, words: OrganizationWords, onClose: () -> Unit) {
    val actions = controls.actions
    var draft by remember { mutableStateOf(SettingsDraft(opened)) }
    val fields = remember { limitFields(rules, opened, words) }
    var texts by remember { mutableStateOf(fields.associate { it.rule.rule to it.opened }) }
    val typed = fields.associate { it.rule.rule to typedLimit(it, texts.getValue(it.rule.rule), words) }
    LaunchedEffect(actions.outcome) { if (actions.outcome == PluginOutcome.Done) { actions.clear(); onClose() } }
    AlertDialog(
        onDismissRequest = { if (!actions.isWorking) onClose() },
        title = { Text(words.text("plugins.settings.title")) },
        text = {
            PluginSettingsForm(draft, fields, texts, typed, actions.offersRuleActions, !actions.isWorking, words, onDraft = { draft = it },
                onText = { rule, text -> texts = texts + (rule to text) }) {
                outcomeText(actions.outcome, words.text("plugins.settings.failed"), words)?.let { Text(it, Modifier.testTag("plugin-write-outcome"), color = MaterialTheme.colorScheme.error) }
            }
        },
        confirmButton = {
            TextButton({
                val sent = draft.copy(limits = limitsToSend(draft.held.limits, typed))
                actions.run { it.save(plugin, sent) }
            }, Modifier.testTag("plugin-settings-save"), enabled = !actions.isWorking && typed.values.none { it is TypedLimit.Problem }) {
                Text(words.text("plugins.settings.save"))
            }
        },
        dismissButton = { TextButton({ actions.clear(); onClose() }, enabled = !actions.isWorking) { Text(words.text("plugins.attach.cancel")) } },
    )
}
