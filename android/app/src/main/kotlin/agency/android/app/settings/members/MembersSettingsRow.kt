package agency.android.app.settings.members

import agency.android.app.desk.HostState
import agency.android.client.organization.members.OrgPeople
import agency.android.client.reading.Reading
import agency.android.settings.SettingsReadFailed
import agency.android.settings.SettingsRow
import agency.android.settings.SettingsWords
import agency.android.settings.members.MembersPane
import agency.android.settings.members.MembersState
import agency.android.settings.members.SeatClaimsState
import agency.android.settings.members.rememberMembers
import agency.android.settings.members.rememberSeatClaims
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.ui.Modifier

/** The owner's reads of the orgs' people for this admission, made when the settings are shown; none for a guest or a node that cannot serve them. */
@Composable
internal fun hostMembers(state: HostState): MembersState? {
    val home = state.organizations ?: return null
    val session by home.organizationSession.collectAsState()
    return key(home) { rememberMembers(session, home::organizations) }
}

/** The claim links and waiting claims beside the people; an answer the owner sends reads the people again, with them still shown. */
@Composable
internal fun hostSeatClaims(state: HostState, members: MembersState?): SeatClaimsState? {
    val claims = state.claims ?: return null
    val home = state.organizations ?: return null
    val session by home.organizationSession.collectAsState()
    return key(claims) { rememberSeatClaims(session, claims.seatClaims, onChanged = { members?.refresh?.invoke() }, people = members?.reading) }
}

/**
 * The row of the orgs' people, the owner's alone. It is left out until the owner's reads have answered and when no org is readable (a guest, or anyone the node refuses); it is kept when a read
 * failed, so that the owner does not lose it in an outage. Its value is a count of the whole: a read that is only in part says it could not be read. The agents are counted only when every
 * org has a count of them.
 */
internal fun membersSettingsRow(
    members: MembersState?, words: SettingsWords, heldNames: agency.android.client.held.HeldNames? = agency.android.client.held.HeldNames.NONE,
    onOpenOrganization: (() -> Unit)? = null, claims: SeatClaimsState? = null,
): SettingsRow? {
    val reading = members?.reading ?: return null
    val title = words.text("rows.members")
    val about = words.text("about.members")
    return when (reading) {
        Reading.Loading -> null
        is Reading.Complete -> if (reading.value.isEmpty()) null else SettingsRow("members", title, about,
            Reading.Complete(countsOf(reading.value, words))) {
            MembersPane(reading.value, members.orgNames, words, Modifier.weight(1f), heldNames = heldNames, onOpenOrganization = onOpenOrganization, claims = claims)
        }
        is Reading.Partial -> SettingsRow("members", title, about, Reading.Unreadable(emptyList())) {
            MembersPane(reading.readSoFar, members.orgNames, words, Modifier.weight(1f), heldNames = heldNames, onOpenOrganization = onOpenOrganization, claims = claims)
            SettingsReadFailed(words, members.retry)
        }
        is Reading.Unreadable -> SettingsRow("members", title, about, Reading.Unreadable(emptyList())) {
            SettingsReadFailed(words, members.retry)
        }
    }
}

private fun countsOf(orgs: List<OrgPeople>, words: SettingsWords): String {
    val people = orgs.sumOf { it.members.size }
    val agents = orgs.mapNotNull { it.agents }
    return if (agents.size < orgs.size) words.text("values.people", "count" to people)
        else words.text("values.peopleAndAgents", "people" to people, "agents" to agents.sum())
}
