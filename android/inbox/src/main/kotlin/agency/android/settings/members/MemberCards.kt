package agency.android.settings.members

import agency.android.client.organization.members.*
import agency.android.settings.SettingsWords
import androidx.compose.foundation.layout.*
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import java.time.Instant

/** One member: who they are and their role, how they are listed, and the devices that sign for them. Plain text throughout. */
@Composable
internal fun MemberCard(member: OrgMember, words: SettingsWords, now: Instant) {
    val locale = LocalConfiguration.current.locales[0]
    Column(Modifier.fillMaxWidth().testTag("member-${member.id}").semantics(mergeDescendants = false) {}, verticalArrangement = Arrangement.spacedBy(2.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(member.label, fontWeight = FontWeight.Bold)
            Text(words.text(if (member.role == MemberRole.MEMBER) "members.roles.member" else "members.roles.answerer"), color = muted())
        }
        val facts = listOfNotNull(
            member.department?.let { words.text("members.department", "id" to it) },
            if (member.isHosted) words.text("members.hosted") else null,
            member.hasSignIn?.let { words.text(if (it) "members.hostedSignIn.set" else "members.hostedSignIn.unset") },
        )
        if (facts.isNotEmpty()) Text(facts.joinToString(" · "), color = muted(), style = MaterialTheme.typography.bodyMedium)
        if (member.devices.isEmpty()) Text(words.text("members.noDevices"), color = muted(), style = MaterialTheme.typography.bodyMedium)
        member.devices.forEach { device ->
            val kind = words.text(if (device.keyKind == KeyKind.ED25519) "members.keyKinds.ed25519" else "members.keyKinds.p256")
            Text(words.text("members.device", "label" to device.label, "kind" to kind, "added" to relativeTime(device.addedAt, now, locale, words)),
                style = MaterialTheme.typography.bodyMedium)
        }
    }
}

/**
 * The seats no one has taken, or the external parties: where a seat is, what to ask each about and who answers for them (named by the members' labels). A seat placed in a unit is said
 * by that unit's name alone, from `units`; where the name is not known, no place is said.
 */
@Composable
internal fun PartyList(
    parties: List<OrgParty>, names: Map<String, String>, empty: String, words: SettingsWords, units: Map<String, String>? = null,
    action: @Composable (OrgParty) -> Unit = {},
) {
    if (parties.isEmpty()) Text(empty, color = muted(), style = MaterialTheme.typography.bodyMedium)
    parties.forEach { party ->
        Column(Modifier.fillMaxWidth().testTag("party-${party.id}"), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(party.label, fontWeight = FontWeight.Bold)
                placeOf(party, units, words)?.let { Text(it, color = muted()) }
            }
            Text(if (party.askAbout.isEmpty()) words.text("members.noTopics") else words.text("members.askAbout", "topics" to party.askAbout.joinToString(", ")),
                color = muted(), style = MaterialTheme.typography.bodyMedium)
            Text(if (party.answeredBy.isEmpty()) words.text("members.ownerAnswers")
                else words.text("members.answeredBy", "names" to party.answeredBy.joinToString(", ") { names[it] ?: it }),
                color = muted(), style = MaterialTheme.typography.bodyMedium)
            action(party)
        }
    }
}

private fun placeOf(party: OrgParty, units: Map<String, String>?, words: SettingsWords): String? =
    // A chart that does not have the unit (the members answer is the newer one) says no place for the seat.
    if (party.unit != null) units?.get(party.unit) else party.department?.let { words.text("members.department", "id" to it) }

/** The changes that wait for the root key's signature: the node's words for each and when it arrived, as plain text. */
@Composable
internal fun HeldList(
    held: List<HeldChange>, words: SettingsWords, now: Instant, names: agency.android.client.held.HeldNames? = agency.android.client.held.HeldNames.NONE,
    seatNames: Map<String, String> = emptyMap(),
) {
    val locale = LocalConfiguration.current.locales[0]
    if (held.isEmpty()) {
        Text(words.text("members.noneHeld"), color = muted(), style = MaterialTheme.typography.bodyMedium)
        return
    }
    Text(words.text("members.heldLead"), color = muted(), style = MaterialTheme.typography.bodyMedium)
    held.forEach { change ->
        val given = change.fields ?: agency.android.client.held.HeldFields(null, "", change.what)
        // A claim names its seat by id; the seat is listed on this screen by its name.
        val fields = if (given.kind == "claimSeat") given.copy(member = seatNames[given.member] ?: given.member) else given
        val what = agency.android.client.held.describeHeldChange(fields, names, words.held)
        Text(words.text("members.heldAt", "what" to what, "when" to relativeTime(change.receivedAt, now, locale, words)),
            Modifier.testTag("held-${change.id}"), style = MaterialTheme.typography.bodyMedium)
    }
}

@Composable
private fun muted() = MaterialTheme.colorScheme.onSurfaceVariant
