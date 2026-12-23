package agency.android.organization.plugins

import agency.android.client.organization.OrganizationChart
import agency.android.client.organization.plugins.*
import agency.android.client.reading.Reading
import agency.android.client.text.shownLabel
import agency.android.inbox.InboxWords
import agency.android.inbox.item.explanation.ExplanationView
import agency.android.inbox.item.explanation.LocalExplanationLinks
import agency.android.client.inbox.explanation.Background
import agency.android.client.inbox.explanation.Explanation
import agency.android.organization.OrganizationWords
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.dp

/**
 * The panels of a unit's plugins on its 状態 tab, the unit's own and those of the units above it, nearest first. Nothing for a viewer who has none (not the owner, or a node
 * without plugins) and nothing while they are asked, as the web draws it; a read that failed says that it cannot be read.
 */
@Composable
internal fun PluginPanels(chart: OrganizationChart, unit: String, reading: PluginsReading, words: OrganizationWords, controls: PluginControls? = null) {
    val read = (reading as? Reading.Complete<PluginsRead>)?.value ?: return
    when (read) {
        PluginsRead.Denied -> Unit
        is PluginsRead.Failed -> Text(words.text("plugins.unread"), Modifier.testTag("plugins-unread"), color = MaterialTheme.colorScheme.onSurfaceVariant)
        is PluginsRead.Ready -> {
            val canAdd = controls != null && controls.specs.any { it.isAttachable }
            var isAdding by remember { mutableStateOf(false) }
            var setting by remember { mutableStateOf<String?>(null) }
            var acted by remember { mutableStateOf<String?>(null) }
            if (read.answer.panels.isNotEmpty() || canAdd) Column(Modifier.fillMaxWidth().testTag("plugin-panels"), verticalArrangement = Arrangement.spacedBy(20.dp)) {
                read.answer.panels.forEach { panel ->
                    PluginPanelView(chart, unit, panel, words, controls, acted == panel.plugin, onSettings = { controls?.actions?.clear(); setting = panel.plugin },
                        onDetach = { acted = panel.plugin; controls?.actions?.run { it.detach(panel.plugin) } })
                }
                if (canAdd) TextButton({ controls?.actions?.clear(); isAdding = true }, Modifier.testTag("plugin-add")) { Text(words.text("plugins.attach.add")) }
            }
            if (isAdding && controls != null) AddPluginDialog(chart, read.answer.org, unit, controls, words) { isAdding = false }
            val own = setting?.let { id -> read.answer.panels.firstOrNull { it.plugin == id && it.unit == unit } }
            if (own?.held != null && controls != null) PluginSettingsDialog(own.plugin, own.held!!, own.rules, controls, words) { setting = null }
        }
    }
}

@Composable
private fun PluginPanelView(chart: OrganizationChart, unit: String, panel: PluginPanel, words: OrganizationWords, controls: PluginControls?, hasActed: Boolean,
    onSettings: () -> Unit, onDetach: () -> Unit) {
    val attachedTo = chart.units.find { it.id == panel.unit }?.label?.let(::shownLabel) ?: shownLabel(panel.unit)
    val meta = listOf(words.text("plugins.kind"), panel.reads, everySaid(panel.everySeconds, words)) +
        listOfNotNull(words.text("plugins.from", "unit" to attachedTo).takeIf { isReference(panel, unit) })
    Column(Modifier.fillMaxWidth().testTag("plugin-panel-${panel.plugin}"), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(panel.label, style = MaterialTheme.typography.titleSmall, modifier = Modifier.semantics { heading() })
        Text(meta.joinToString(" · "), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        if (panel.rules.isNotEmpty()) Text(rulesLine(panel.rules, words),
            Modifier.testTag("plugin-rules-${panel.plugin}"), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        PluginBody(panel, words)
        // A panel attached to a unit above has neither, and nor has one whose attachment the node did not give back whole: a save would drop what it holds.
        if (controls != null && panel.unit == unit && panel.held != null) Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            TextButton(onSettings, Modifier.testTag("plugin-settings-${panel.plugin}"), enabled = !controls.actions.isWorking) { Text(words.text("plugins.settings.open")) }
            TextButton(onDetach, Modifier.testTag("plugin-detach-${panel.plugin}"), enabled = !controls.actions.isWorking) { Text(words.text("plugins.attach.detach")) }
        }
        if (hasActed && controls != null) outcomeText(controls.actions.outcome, words.text("plugins.attach.detachFailed"), words)?.let {
            Text(it, Modifier.testTag("plugin-detach-outcome-${panel.plugin}"), color = MaterialTheme.colorScheme.error)
        }
    }
}

@Composable
private fun PluginBody(panel: PluginPanel, words: OrganizationWords) {
    when (panel.state) {
        PanelState.WAITING -> LinearProgressIndicator(Modifier.width(120.dp).height(3.dp).testTag("plugin-loading-${panel.plugin}"))
        PanelState.OK -> shownParts(panel).takeIf { it.isNotEmpty() }?.let { parts ->
            val inbox = InboxWords.forLanguage(LocalConfiguration.current.locales[0].language)
            // A plugin's words are drawn as text: no address in them is a link.
            CompositionLocalProvider(LocalExplanationLinks provides false) {
                ExplanationView(Explanation("", Background("", "", "", emptyList()), parts), panel.label, inbox, wide = false)
            }
        }
        PanelState.STALE, PanelState.UNREADABLE -> Text(words.text("plugins.unread"), Modifier.testTag("plugin-unread-${panel.plugin}"), color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

/** How often a plugin is read, in the web's words: in the unit that says it exactly, and in the singular for one. */
internal fun everySaid(seconds: Long, words: OrganizationWords): String {
    val every = everyOf(seconds)
    return words.text("plugins.every.${every.unit.name.lowercase()}.${if (every.count == 1L) "one" else "many"}", "count" to every.count.toString())
}
