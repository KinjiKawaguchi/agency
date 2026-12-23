package agency.android.organization.plugins

import agency.android.client.organization.OrganizationChart
import agency.android.client.organization.plugins.*
import agency.android.client.text.shownLabel
import agency.android.inbox.item.explanation.toneStyle
import agency.android.client.inbox.explanation.Tone
import agency.android.organization.OrganizationWords
import agency.android.organization.budget.Muted
import agency.android.organization.tasks.progress.formatDuration
import agency.android.organization.tasks.progress.tidy
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

/**
 * The rules of a unit's plugins as rules to keep, put into the few things a screen draws: the node decides where a rule stands and the page works none of it out again. A rule is of a plugin,
 * and of the unit the plugin is attached to when that is above the one shown.
 */
internal data class RuleToKeep(val plugin: String, val pluginLabel: String, val attachedTo: String, val isReference: Boolean, val rule: PanelRule)

/** The rules of a unit's panels, in the node's order: the nearest attachment first, each plugin's rules as it lists them. */
internal fun rulesToKeep(panels: List<PluginPanel>, unit: String): List<RuleToKeep> =
    panels.flatMap { panel -> panel.rules.map { RuleToKeep(panel.plugin, panel.label, panel.unit, isReference(panel, unit), it) } }

/** The items that break a rule: only for a rule the node says is broken and only when the plugin named some. */
internal fun beyondOf(one: RuleToKeep): Beyond? = one.rule.beyond?.takeIf { one.rule.state == RuleState.BROKEN && it.items.isNotEmpty() }

/** A figure of a rule in its unit, as the node gave it: the text is the node's decimal and is never turned into another number, except that a span is written in the unit that reads best. */
internal fun figureText(unit: RuleUnit, value: String, words: OrganizationWords): String = when (unit) {
    RuleUnit.SECONDS -> value.toDoubleOrNull()?.let { seconds ->
        if (seconds < 60) words.text("plugins.rules.value.seconds", "value" to tidy(seconds)) else formatDuration(Math.round(seconds), words)
    } ?: value
    RuleUnit.COUNT -> words.text("plugins.rules.value.count", "value" to value)
    RuleUnit.PERCENT -> words.text("plugins.rules.value.percent", "value" to value)
    RuleUnit.RATIO, RuleUnit.OTHER -> words.text("plugins.rules.value.ratio", "value" to value)
}

/** The words of a kind's limit: 上限 for a maximum, 下限 for a minimum. A kind this client does not know has none, for either would say a direction it does not know. */
private val limitKeys = mapOf(RuleKind.AT_MOST to "atMost", RuleKind.AT_LEAST to "atLeast")

/**
 * The figures a rule shows under its name: the measure where the plugin gave one, and the limit where the owner or the plugin set one, named by the rule's kind. A rule that is off says it
 * has no limit. The limit of a kind this client does not know is left out.
 */
internal fun figuresOf(rule: PanelRule, words: OrganizationWords): List<String> {
    val now = rule.measure?.let { listOf(words.text("plugins.rules.now", "value" to figureText(rule.unit, it, words))) }.orEmpty()
    val kind = limitKeys[rule.kind] ?: return now
    rule.limit?.let { return now + words.text("plugins.rules.limit.$kind", "value" to figureText(rule.unit, it, words)) }
    return if (rule.state == RuleState.OFF) now + words.text("plugins.rules.noLimit.$kind") else now
}

@Composable
internal fun RulesToKeepSection(rules: List<RuleToKeep>, chart: OrganizationChart, hasTargets: Boolean, words: OrganizationWords) {
    Column(Modifier.fillMaxWidth().testTag("rules-to-keep"), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text(words.text("plugins.rules.title"), style = MaterialTheme.typography.titleMedium, modifier = Modifier.semantics { heading() })
        if (!hasTargets) Muted(words.text("plugins.rules.scope"), Modifier.testTag("rules-scope"))
        rules.forEach { RuleRow(it, chart, words) }
    }
}

@Composable
private fun RuleRow(one: RuleToKeep, chart: OrganizationChart, words: OrganizationWords) {
    val isBroken = one.rule.state == RuleState.BROKEN
    val unitLabel = chart.units.find { it.id == one.attachedTo }?.label?.let { shownLabel(it) } ?: shownLabel(one.attachedTo)
    val meta = listOf(one.pluginLabel) + listOfNotNull(words.text("plugins.from", "unit" to unitLabel).takeIf { one.isReference }) + figuresOf(one.rule, words)
    val beyond = beyondOf(one)
    val amber = toneStyle(Tone.WARN).color
    Row(Modifier.fillMaxWidth().testTag("rule-${one.plugin}-${one.rule.rule}"), horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.Top) {
        // A rule that is not kept has a thin amber rule at its left: a shape as well as a colour, and its state word says it in words.
        Box(Modifier.width(3.dp).heightIn(min = 36.dp).fillMaxHeight().background(if (isBroken) amber else MaterialTheme.colorScheme.outlineVariant))
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(one.rule.label, fontWeight = FontWeight.Bold)
            Text(meta.joinToString(" · "), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            if (beyond != null) Text("${words.text("plugins.rules.beyond.label")} ${beyond.items.joinToString(words.text("plugins.rules.beyond.separator"))}",
                Modifier.testTag("rule-beyond-${one.plugin}-${one.rule.rule}"), style = MaterialTheme.typography.bodySmall, color = amber)
        }
        Text(if (beyond == null) words.text("plugins.rules.states.${one.rule.state.name.lowercase()}")
            else words.text("plugins.rules.beyond.count.${if (beyond.count == 1L) "one" else "many"}", "count" to beyond.count.toString()),
            Modifier.testTag("rule-state-${one.plugin}-${one.rule.rule}"), style = MaterialTheme.typography.labelLarge, color = if (isBroken) amber else MaterialTheme.colorScheme.onSurfaceVariant)
    }
}
