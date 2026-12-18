package agency.android.organization.member

import agency.android.client.organization.ChartMember
import agency.android.client.organization.ChartMemberKind
import agency.android.client.text.shownLabel
import agency.android.organization.OrganizationWords
import agency.android.organization.state.EventLine
import agency.android.organization.state.teamNames
import agency.android.organization.state.unitTime
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp

/**
 * What a member is doing now: the state their team gives (or why there is none), and their recent activity under the names the teams give them. `recent` is null where the page has no
 * such section: a person no team names.
 */
@Composable
internal fun MemberNow(member: ChartMember, isViewer: Boolean, reading: NowReading, recent: RecentSection?, words: OrganizationWords) {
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
        if (recent != null) Recent(recent, words)
    }
}

@Composable
private fun Recent(section: RecentSection, words: OrganizationWords) {
    Text(words.text("person.recent.title"), Modifier.padding(top = 8.dp), style = MaterialTheme.typography.labelMedium,
        color = MaterialTheme.colorScheme.onSurfaceVariant)
    when (section) {
        RecentSection.NoTeam -> Muted(words.text("person.recent.noTeam"))
        RecentSection.Awaiting -> LinearProgressIndicator(Modifier.fillMaxWidth().testTag("member-recent-loading"))
        is RecentSection.Known -> {
            section.rows.forEach { row ->
                Row(Modifier.fillMaxWidth().padding(vertical = 6.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    Text(unitTime(row.event.at, words), Modifier.width(110.dp), style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant)
                    Column(Modifier.weight(1f)) {
                        if (row.team != null) Text(shownLabel(row.team), style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        EventLine(row.event, words)
                    }
                }
                HorizontalDivider()
            }
            if (section.isEmpty) Muted(words.text("person.recent.empty"))
            if (section.unread.isNotEmpty()) Muted(words.text("person.recent.unread", "teams" to teamNames(section.unread, LocalConfiguration.current.locales[0].language)))
        }
    }
}

@Composable
private fun Muted(text: String) = Text(text, color = MaterialTheme.colorScheme.onSurfaceVariant)
