package agency.android.settings.members

import agency.android.client.organization.members.MemberNode
import agency.android.client.organization.members.OrgPeople
import agency.android.settings.SettingsWords
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import java.time.Instant

/**
 * What the node says of the people of an org, for its owner: the members and their devices, the count of its agents (with a way to the organization, where they are seen), the accounts that
 * only run teams, the seats no one has taken, and the external parties. The org is chosen among the ones the owner can read; the one chosen is the first when it is not among them. Read only.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun MembersPane(
    orgs: List<OrgPeople>, orgNames: Map<String, String>, words: SettingsWords, modifier: Modifier = Modifier, now: () -> Instant = Instant::now,
    heldNames: agency.android.client.held.HeldNames? = agency.android.client.held.HeldNames.NONE,
    onOpenOrganization: (() -> Unit)? = null,
) {
    var chosen by rememberSaveable { mutableStateOf<String?>(null) }
    val shown = orgs.firstOrNull { it.org == chosen } ?: orgs.firstOrNull() ?: return
    Column(modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(20.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        if (orgs.size > 1) {
            Text(words.text("members.org"), style = MaterialTheme.typography.bodyMedium)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                orgs.forEach { one ->
                    FilterChip(selected = one.org == shown.org, onClick = { chosen = one.org }, modifier = Modifier.testTag("members-org-${one.org}"),
                        label = { Text(orgNames[one.org] ?: one.org) })
                }
            }
        }
        val at = now()
        Section(words.text("members.heading")) {
            if (shown.members.isEmpty()) Text(words.text("members.none"), color = MaterialTheme.colorScheme.onSurfaceVariant)
            shown.members.forEach { MemberCard(it, words, at) }
        }
        shown.agents?.let { agents -> Section(words.text("members.agents")) { AgentCount(agents, words, onOpenOrganization) } }
        if (shown.nodes.isNotEmpty()) Section(words.text("members.nodes")) { shown.nodes.forEach { NodeLine(it, words) } }
        val names = shown.members.associate { it.id to it.label }
        Section(words.text("members.seats")) {
            if (shown.unitLabels == null && shown.seats.any { it.unit != null }) Text(words.text("members.unitsUnread"), color = MaterialTheme.colorScheme.onSurfaceVariant)
            PartyList(shown.seats, names, words.text("members.noSeats"), words, shown.unitLabels)
        }
        Section(words.text("members.externals")) { PartyList(shown.externals, names, words.text("members.noExternals"), words) }
        Section(words.text("members.held")) { HeldList(shown.held, words, at, heldNames) }
    }
}

@Composable
private fun AgentCount(agents: Int, words: SettingsWords, onOpenOrganization: (() -> Unit)?) {
    FlowRow(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
        Text(words.text("members.agentsCount", "count" to agents), Modifier.testTag("members-agent-count").align(Alignment.CenterVertically))
        val pointer = words.text("members.agentsPointer")
        if (onOpenOrganization == null) Text(pointer, color = MaterialTheme.colorScheme.onSurfaceVariant)
        else TextButton(onOpenOrganization, Modifier.testTag("members-open-organization")) { Text(pointer) }
    }
}

@Composable
private fun NodeLine(node: MemberNode, words: SettingsWords) {
    Column(Modifier.fillMaxWidth().testTag("members-node-${node.id}")) {
        Text(node.label, fontWeight = FontWeight.Bold)
        Text(words.text("members.runsTeamsOnly"), color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)
    }
}

@Composable
private fun Section(heading: String, content: @Composable ColumnScope.() -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text(heading, Modifier.semantics { heading() }, style = MaterialTheme.typography.titleMedium)
        content()
    }
}
