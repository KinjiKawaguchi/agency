package agency.android.organization.plugins

import agency.android.client.inbox.explanation.Part
import agency.android.client.organization.plugins.PanelRule
import agency.android.client.organization.plugins.PanelState
import agency.android.client.organization.plugins.PluginPanel

/**
 * What a unit's plugins say, put into the few things a screen draws and nothing else: the node decides (a panel's state, whether a rule is kept) and the page works none of it
 * out again. A state the client does not know is already a panel that cannot be read (the reader says so), so no word here is taken for the good one.
 */
internal enum class EveryUnit { SECONDS, MINUTES, HOURS, DAYS }

internal data class Every(val unit: EveryUnit, val count: Long)

/** How often the panel is read, in the unit that says it exactly: whole days, then whole hours, then whole minutes, and seconds for the rest. */
internal fun everyOf(seconds: Long): Every = when {
    seconds % 86_400 == 0L -> Every(EveryUnit.DAYS, seconds / 86_400)
    seconds % 3_600 == 0L -> Every(EveryUnit.HOURS, seconds / 3_600)
    seconds % 60 == 0L -> Every(EveryUnit.MINUTES, seconds / 60)
    else -> Every(EveryUnit.SECONDS, seconds)
}

/** Whether the panel is attached to a unit above the one shown: the unit shows it as a reference. */
internal fun isReference(panel: PluginPanel, unit: String): Boolean = panel.unit != unit

/** The parts a panel draws: those of a current answer, and none for one that is waiting, stale or cannot be read: a last good answer is never drawn as if it were current. */
internal fun shownParts(panel: PluginPanel): List<Part> = if (panel.state == PanelState.OK) panel.parts else emptyList()

/** The labels of the rules a panel keeps, in the order the node gave them. */
internal fun ruleLabels(rules: List<PanelRule>): List<String> = rules.map { it.label }

/** The line of the rules a panel keeps: the web's words before the first label, between two and after the last. */
internal fun rulesLine(rules: List<PanelRule>, words: agency.android.organization.OrganizationWords): String =
    words.text("plugins.rules.prefix") + ruleLabels(rules).joinToString(words.text("plugins.rules.separator")) + words.text("plugins.rules.suffix")
