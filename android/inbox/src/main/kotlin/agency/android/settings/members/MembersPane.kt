package agency.android.settings.members

import agency.android.client.organization.claims.ClaimsRead
import agency.android.client.organization.claims.WaitingClaim
import agency.android.client.organization.members.MemberNode
import agency.android.client.organization.members.OrgPeople
import agency.android.settings.SettingsWords
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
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
 * only run teams, the seats no one has taken, and the external parties. The org is chosen among the ones the owner can read; the one chosen is the first when it is not among them. With
 * [claims], the people who wait to take a seat come first, and on the node that holds the org's root key each seat no one waits for offers its claim link.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun MembersPane(
    orgs: List<OrgPeople>, orgNames: Map<String, String>, words: SettingsWords, modifier: Modifier = Modifier, now: () -> Instant = Instant::now,
    heldNames: agency.android.client.held.HeldNames? = agency.android.client.held.HeldNames.NONE,
    onOpenOrganization: (() -> Unit)? = null, claims: SeatClaimsState? = null,
) {
    var chosen by rememberSaveable { mutableStateOf<String?>(null) }
    var linkFor by remember { mutableStateOf<Pair<String, String>?>(null) }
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
        val waiting = (claims?.waiting as? ClaimsRead.Ready)?.claims.orEmpty().filter { it.org == shown.org }
        if (claims?.waiting is ClaimsRead.Failed) UnreadClaims(words, claims.retry)
        if (claims != null && waiting.isNotEmpty()) Section(words.text("members.claims.heading")) { WaitingClaimRows(waiting, shown.held, claims, words) }
        Section(words.text("members.heading")) {
            if (shown.members.isEmpty()) Text(words.text("members.none"), color = MaterialTheme.colorScheme.onSurfaceVariant)
            shown.members.forEach { MemberCard(it, words, at) }
        }
        shown.agents?.let { agents -> Section(words.text("members.agents")) { AgentCount(agents, words, onOpenOrganization) } }
        if (shown.nodes.isNotEmpty()) Section(words.text("members.nodes")) { shown.nodes.forEach { NodeLine(it, words) } }
        val names = shown.members.associate { it.id to it.label }
        Seats(shown, names, words, claims, waiting) { linkFor = shown.org to it }
        Section(words.text("members.externals")) { PartyList(shown.externals, names, words.text("members.noExternals"), words) }
        Held(shown, waiting, words, at, heldNames)
    }
    val seat = linkFor?.takeIf { it.first == shown.org }?.let { (_, id) -> shown.seats.firstOrNull { it.id == id } }
    if (claims != null && seat != null) ClaimLinkSheet(seat.label, words, { email -> claims.makeLink(shown.org, seat.id, email) }) { linkFor = null }
}

/** The seats no one has taken. [onLink] is offered where the node can make a seat's claim link and the waiting claims are read. */
@Composable
private fun Seats(
    shown: OrgPeople, names: Map<String, String>, words: SettingsWords, claims: SeatClaimsState?, waiting: List<WaitingClaim>, onLink: (seat: String) -> Unit,
) {
    Section(words.text("members.seats")) {
        if (shown.unitLabels == null && shown.seats.any { it.unit != null }) Text(words.text("members.unitsUnread"), color = MaterialTheme.colorScheme.onSurfaceVariant)
        val isOffering = shown.canInvite && claims?.waiting is ClaimsRead.Ready
        PartyList(shown.seats, names, words.text("members.noSeats"), words, shown.unitLabels) { seat ->
            // A newer link ends the claim made with the older one, so a seat someone waits for offers none.
            if (isOffering && waiting.none { it.seat == seat.id }) OutlinedButton({ onLink(seat.id) }, Modifier.testTag("claim-link-${seat.id}")) {
                Text(words.text("members.link.make"))
            }
        }
    }
}

/** The changes that wait for the root key. A confirmation that a waiting claim's card already says is not said again. */
@Composable
private fun Held(shown: OrgPeople, waiting: List<WaitingClaim>, words: SettingsWords, at: Instant, heldNames: agency.android.client.held.HeldNames?) {
    val listed = shown.held.filterNot { change -> waiting.any { change.isConfirmationOf(it.seat) } }
    if (listed.isEmpty() && shown.held.isNotEmpty()) return
    Section(words.text("members.held")) { HeldList(listed, words, at, heldNames, shown.seats.associate { it.id to it.label }) }
}

@Composable
private fun UnreadClaims(words: SettingsWords, onRetry: () -> Unit) {
    Column(Modifier.testTag("claims-unread"), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(words.text("members.claims.unread"), color = MaterialTheme.colorScheme.onSurfaceVariant)
        OutlinedButton(onRetry) { Text(words.text("failed.retry")) }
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
