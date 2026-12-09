package agency.android.organization.member

import agency.android.client.organization.ChartMember
import agency.android.client.organization.ChartMemberKind
import agency.android.client.organization.state.UnitRead
import agency.android.client.text.shownLabel
import agency.android.organization.OrganizationWords
import agency.android.organization.state.EventLine
import agency.android.organization.state.FlowReading
import agency.android.organization.state.unitTime
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import java.time.Clock
import java.time.Instant

/** What an agent is doing now: the state its team gives (or why there is none), and its recent activity under the name the team gives it. */
@Composable
internal fun MemberNow(member: ChartMember, isViewer: Boolean, teamLabel: String?, reading: NowReading, flow: FlowReading, words: OrganizationWords,
    clock: Clock) {
    Section(words.text(if (isViewer) "person.now.titleYou" else "person.now.title")) {
        when (reading) {
            NowReading.Awaiting -> LinearProgressIndicator(Modifier.width(80.dp).height(3.dp).testTag("member-state-loading"))
            NowReading.TeamFailed -> Muted(words.text("person.now.teamFailed"))
            NowReading.NotReported -> Muted(words.text(if (member.kind == ChartMemberKind.AGENT) "person.now.unreadable" else "person.now.human"))
            is NowReading.Known -> {
                if (headStateOf(reading) == null) Muted(words.text(if (member.kind == ChartMemberKind.AGENT) "person.now.unreadable" else "person.now.human"))
                if (reading.state.note.isNotEmpty()) Muted(reading.state.note)
            }
        }
        Recent(member, teamLabel, reading, flow, words, clock)
    }
}

@Composable
private fun Recent(member: ChartMember, teamLabel: String?, reading: NowReading, flow: FlowReading, words: OrganizationWords, clock: Clock) {
    // A team that does not name the member has no events of theirs to list and none to say are missing: no heading over nothing.
    if (reading == NowReading.NotReported && member.team != null) return
    Text(words.text("person.recent.title"), Modifier.padding(top = 8.dp), style = MaterialTheme.typography.labelMedium,
        color = MaterialTheme.colorScheme.onSurfaceVariant)
    if (member.team == null || teamLabel == null) return Muted(words.text("person.recent.noTeam"))
    val name = (reading as? NowReading.Known)?.state?.name
    val recent = recentOf(flow.events, name, Instant.now(clock))
    val answer = flow.answer
    when {
        recent.isNotEmpty() -> recent.forEach { event ->
            Row(Modifier.fillMaxWidth().padding(vertical = 6.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                Text(unitTime(event.at, words), Modifier.width(110.dp), style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant)
                Column(Modifier.weight(1f)) { EventLine(event, words) }
            }
            HorizontalDivider()
        }
        answer == null || reading == NowReading.Awaiting -> LinearProgressIndicator(Modifier.fillMaxWidth().testTag("member-recent-loading"))
        answer is UnitRead.Ready -> if (name != null) Muted(words.text("person.recent.empty"))
        answer is UnitRead.Failed || answer == UnitRead.Unavailable -> Muted(words.text("person.recent.unread", "teams" to shownLabel(teamLabel)))
    }
}

@Composable
private fun Muted(text: String) = Text(text, color = MaterialTheme.colorScheme.onSurfaceVariant)
