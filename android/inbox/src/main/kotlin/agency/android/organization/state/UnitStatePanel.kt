package agency.android.organization.state

import agency.android.client.organization.OrganizationChart
import agency.android.client.organization.state.*
import agency.android.organization.OrganizationWords
import agency.android.organization.plugins.PluginPanels
import agency.android.organization.plugins.PluginsReading
import agency.android.client.text.shownLabel
import agency.android.inbox.R
import agency.android.talk.AgentMark
import agency.android.talk.TalkIconButton
import agency.android.talk.TalkWords
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.Canvas
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

@Composable
internal fun UnitStatePanel(chart: OrganizationChart, unit: String,
    agents: Map<String, UnitRead<List<AgentState>>>, flows: Map<String, FlowReading>, links: UnitTalkLinks? = null,
    plugins: PluginsReading? = null, pluginControls: agency.android.organization.plugins.PluginControls? = null,
    talkCustody: TalkCustodyControls? = null, onOpenMember: ((String) -> Unit)? = null) {
    val words = OrganizationWords.forLanguage(LocalConfiguration.current.locales[0].language)
    Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
            Text(words.text("state.title"), style = MaterialTheme.typography.titleMedium, modifier = Modifier.semantics { heading() })
            val live = if (MaterialTheme.colorScheme.surface.luminance() < .5f) Color(0xFF3CCF82) else Color(0xFF148A4F)
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                Canvas(Modifier.size(8.dp)) { drawCircle(live) }
                Text(words.text("state.live"), color = live, style = MaterialTheme.typography.labelMedium)
            }
        }
        talkCustody?.let { TalkCustodyCard(chart.units.find { one -> one.id == unit }?.team?.talkCustody, it, words) }
        BoxWithConstraints {
            if (maxWidth >= 720.dp) Row(horizontalArrangement = Arrangement.spacedBy(28.dp)) {
                Column(Modifier.weight(1f)) { UnitAgents(chart, unit, agents, words, links, onOpenMember) }
                Column(Modifier.weight(1.5f)) { UnitFlow(chart, unit, flows, words) }
            } else Column(verticalArrangement = Arrangement.spacedBy(24.dp)) {
                Column { UnitAgents(chart, unit, agents, words, links, onOpenMember) }
                Column { UnitFlow(chart, unit, flows, words) }
            }
        }
        if (plugins != null) PluginPanels(chart, unit, plugins, words, pluginControls)
    }
}

@Composable
private fun UnitAgents(chart: OrganizationChart, unit: String, readings: Map<String, UnitRead<List<AgentState>>>, words: OrganizationWords,
    links: UnitTalkLinks?, onOpenMember: ((String) -> Unit)?) {
    val agents = agentsUnder(chart, unit, readings)
    val talk = TalkWords.forLanguage(LocalConfiguration.current.locales[0].language)
    UnitColumnHeading(words.text("state.agents.title"))
    if (agents.isEmpty()) Text(words.text("state.agents.none"), Modifier.padding(top = 8.dp), color = MaterialTheme.colorScheme.onSurfaceVariant)
    agents.forEach { agent ->
        Row(Modifier.fillMaxWidth().padding(vertical = 10.dp), horizontalArrangement = Arrangement.spacedBy(10.dp),
            verticalAlignment = Alignment.CenterVertically) {
            AgentMark(agent.state?.state, talk)
            Column(Modifier.weight(1f).then(if (onOpenMember == null) Modifier
                else Modifier.clickable(role = Role.Button) { onOpenMember(agent.member.id) })) {
                Text(agency.android.client.text.shownLabel(agent.member.label), fontWeight = FontWeight.Bold)
                val state = agent.state
                if (state == null && agent.member.team != null && agent.member.team !in readings) {
                    LinearProgressIndicator(Modifier.width(80.dp).height(3.dp).testTag("agent-loading-${agent.member.id}"))
                } else if (state == null || state.state == "unknown") {
                    Text(words.text("state.agents.unreadable"), color = MaterialTheme.colorScheme.onSurfaceVariant)
                } else if (state.state != "away" && state.since != null) {
                    Text(words.text("state.agents.since", "time" to unitTime(state.since!!, words)),
                        style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
                if (!state?.note.isNullOrEmpty()) Text(state.note, style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
            links?.targets?.orgAgentEntry(chart.org, agent.member.id)?.let { entry ->
                TalkIconButton(R.drawable.talk_chat, talk.text("talkToNamed", "label" to shownLabel(entry.label))) { links.open(entry.key) }
            }
        }
        HorizontalDivider()
    }
}

@Composable
internal fun UnitColumnHeading(text: String) {
    Text(text, Modifier.padding(bottom = 6.dp).semantics { heading() }, style = MaterialTheme.typography.labelMedium,
        color = MaterialTheme.colorScheme.onSurfaceVariant)
    HorizontalDivider()
}
