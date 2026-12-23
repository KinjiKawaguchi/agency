package agency.android.organization.plugins

import agency.android.client.organization.plugins.*
import agency.android.organization.OrganizationWords
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp

/** What the settings sheet of a plugin holds. A node that does not take a notice or a request of a broken rule is offered neither. [outcome] is what a save came to, drawn last. */
@Composable
internal fun PluginSettingsForm(draft: SettingsDraft, fields: List<LimitField>, texts: Map<String, String>, typed: Map<String, TypedLimit>, offersRuleActions: Boolean,
    isEnabled: Boolean, words: OrganizationWords, onDraft: (SettingsDraft) -> Unit, onText: (String, String) -> Unit, outcome: @Composable () -> Unit = {}) {
    Column(Modifier.verticalScroll(rememberScrollState()).testTag("plugin-settings-sheet"), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Heading(words.text("plugins.settings.interval"))
        draft.intervals.forEach { seconds ->
            Row(Modifier.fillMaxWidth().selectable(draft.everySeconds == seconds, enabled = isEnabled, role = Role.RadioButton) { onDraft(draft.copy(everySeconds = seconds)) }
                .testTag("plugin-interval-$seconds"), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                RadioButton(draft.everySeconds == seconds, null, enabled = isEnabled)
                Text(everySaid(seconds, words))
            }
        }
        if (fields.isNotEmpty()) {
            Heading(words.text("plugins.rules.title"))
            fields.forEach { field ->
                val rule = field.rule.rule
                LimitRow(field, texts.getValue(rule), typed.getValue(rule), isEnabled, words) { onText(rule, it) }
            }
            Note(words.text("plugins.limits.note"))
        }
        Heading(words.text("plugins.settings.onBroken"))
        CheckRow(draft.marks, words.text("plugins.settings.mark"), "plugin-mark-option", isEnabled) { onDraft(draft.copy(marks = it)) }
        if (offersRuleActions) {
            CheckRow(draft.notifies, words.text("plugins.settings.notify"), "plugin-notify-option", isEnabled) { onDraft(draft.copy(notifies = it)) }
            CheckRow(draft.requests, words.text("plugins.settings.request"), "plugin-request-option", isEnabled) { onDraft(draft.copy(requests = it)) }
            Note(words.text("plugins.settings.requestNote"), Modifier.testTag("plugin-request-note"))
        }
        outcome()
    }
}

@Composable
private fun Heading(text: String) = Text(text, style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)

@Composable
private fun Note(text: String, modifier: Modifier = Modifier) = Text(text, modifier, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)

@Composable
private fun CheckRow(isChecked: Boolean, label: String, tag: String, isEnabled: Boolean, onChange: (Boolean) -> Unit) {
    Row(Modifier.fillMaxWidth().toggleable(isChecked, enabled = isEnabled, role = Role.Checkbox, onValueChange = onChange).testTag(tag),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Checkbox(isChecked, null, enabled = isEnabled)
        Text(label)
    }
}

/** A rule's name, what it measures and which side of the limit keeps it, and the field. Under an empty field stands the plugin's own limit, where it has one. */
@Composable
private fun LimitRow(field: LimitField, text: String, typed: TypedLimit, isEnabled: Boolean, words: OrganizationWords, onText: (String) -> Unit) {
    val rule = field.rule
    val isDuration = rule.unit == RuleUnit.SECONDS
    val side = if (rule.kind == RuleKind.AT_LEAST) "atLeast" else "atMost"
    val suffix = if (rule.unit == RuleUnit.COUNT || rule.unit == RuleUnit.PERCENT) words.text("plugins.limits.suffix.${rule.unit.name.lowercase()}") else ""
    val problem = (typed as? TypedLimit.Problem)?.let { words.text(it.key) }
    val standing = rule.limit?.takeIf { field.own == null && text.isBlank() }?.let { words.text("plugins.limits.standing", "value" to figureText(rule.unit, it, words)) }
    val hint = problem ?: standing ?: if (isDuration) words.text("goal.edit.durationHint") else null
    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
        Text(rule.label, fontWeight = FontWeight.Bold)
        Note("${words.text("plugins.limits.unit.${rule.unit.name.lowercase()}")} · ${words.text("plugins.limits.side.$side")}")
        OutlinedTextField(text, onText, Modifier.fillMaxWidth().testTag("plugin-limit-${rule.rule}"), enabled = isEnabled, singleLine = true, isError = problem != null,
            placeholder = { Text(words.text("plugins.rules.states.off")) },
            suffix = suffix.takeIf { it.isNotEmpty() }?.let { { Text(it) } },
            supportingText = hint?.let { { Text(it) } },
            // A duration is written with its units (`2d`), which a number pad cannot type.
            keyboardOptions = KeyboardOptions(keyboardType = if (isDuration) KeyboardType.Text else KeyboardType.Decimal))
    }
}
