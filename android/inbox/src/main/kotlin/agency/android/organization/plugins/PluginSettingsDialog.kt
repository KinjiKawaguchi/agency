package agency.android.organization.plugins

import agency.android.client.organization.plugins.*
import agency.android.organization.OrganizationWords
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag

/** What the sheet holds since it was opened on [opened]: the choices, and the text in each rule's field. */
internal class SettingsSheetState(opened: HeldAttachment, rules: List<PanelRule>, private val words: OrganizationWords) {
    var draft by mutableStateOf(SettingsDraft(opened))
    val fields = limitFields(rules, opened, words)
    var texts by mutableStateOf(fields.associate { it.rule.rule to it.opened })
        private set
    val typed: Map<String, TypedLimit> get() = fields.associate { it.rule.rule to typedLimit(it, texts.getValue(it.rule.rule), words) }

    /** What a save sends, or null while a limit typed is one the node would not take. */
    val toSend: SettingsDraft?
        get() = typed.let { now -> if (now.values.any { it is TypedLimit.Problem }) null else draft.copy(limits = limitsToSend(draft.held.limits, now)) }

    fun write(rule: String, text: String) { texts = texts + (rule to text) }
}

/**
 * 「設定」: how often the plugin is read, the limits of its rules, and what a broken rule does. It is opened on what the attachment held then, and a save is sent only if it still does.
 * A save is not offered while a limit typed is one the node would not take.
 */
@Composable
internal fun PluginSettingsDialog(plugin: String, opened: HeldAttachment, rules: List<PanelRule>, controls: PluginControls, words: OrganizationWords, onClose: () -> Unit) {
    val actions = controls.actions
    val state = remember { SettingsSheetState(opened, rules, words) }
    LaunchedEffect(actions.outcome) { if (actions.outcome == PluginOutcome.Done) { actions.clear(); onClose() } }
    AlertDialog(
        onDismissRequest = { if (!actions.isWorking) onClose() },
        title = { Text(words.text("plugins.settings.title")) },
        text = {
            PluginSettingsForm(state.draft, state.fields, state.texts, state.typed, actions.offersRuleActions, !actions.isWorking, words, onDraft = { state.draft = it },
                onText = state::write) {
                outcomeText(actions.outcome, words.text("plugins.settings.failed"), words)?.let { Text(it, Modifier.testTag("plugin-write-outcome"), color = MaterialTheme.colorScheme.error) }
            }
        },
        confirmButton = {
            val toSend = state.toSend
            TextButton({ toSend?.let { sent -> actions.run { it.save(plugin, sent) } } }, Modifier.testTag("plugin-settings-save"), enabled = !actions.isWorking && toSend != null) {
                Text(words.text("plugins.settings.save"))
            }
        },
        dismissButton = { TextButton({ actions.clear(); onClose() }, enabled = !actions.isWorking) { Text(words.text("plugins.attach.cancel")) } },
    )
}
