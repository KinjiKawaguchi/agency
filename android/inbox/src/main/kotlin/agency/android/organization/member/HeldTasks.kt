package agency.android.organization.member

import agency.android.client.organization.ChartMember
import agency.android.client.organization.ChartMemberKind
import agency.android.client.organization.OrganizationChart
import agency.android.client.text.shownLabel
import agency.android.organization.OrganizationWords
import agency.android.organization.tasks.shortTitle
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp

/**
 * The tasks a member holds: in progress, waiting for release and next, by project, and how many are in the backlog, as the member's team names them. A task and
 * the backlog line open the team's tasks narrowed to that name (`onOpenTasks(team, name)`); a read that failed has its retry.
 */
@Composable
internal fun HeldTasks(chart: OrganizationChart, member: ChartMember, reading: HeldReading, words: OrganizationWords,
    onRetry: () -> Unit, onOpenTasks: (String, String) -> Unit) {
    val count = (reading as? HeldReading.Known)?.held?.groups?.sumOf { it.tasks.size }
    Section(listOfNotNull(words.text("person.held.title"), count?.toString()).joinToString(" ")) {
        when (reading) {
            HeldReading.Awaiting -> LinearProgressIndicator(Modifier.width(80.dp).height(3.dp).testTag("member-held-loading"))
            HeldReading.Failed -> Column {
                Muted(words.text("readFailed"))
                TextButton(onRetry, Modifier.testTag("member-held-retry")) { Text(words.text("retry")) }
            }
            HeldReading.Unnamed -> Muted(words.text(if (member.kind == ChartMemberKind.AGENT) "person.held.unnamed" else "person.held.unnamedMember"))
            is HeldReading.Unread -> Muted(words.text("person.held.unread", "teams" to shownLabel(labelOf(chart, reading.team))))
            is HeldReading.Known -> HeldList(chart, reading, words, onOpenTasks)
        }
    }
}

@Composable
private fun HeldList(chart: OrganizationChart, reading: HeldReading.Known, words: OrganizationWords, onOpenTasks: (String, String) -> Unit) {
    val open = { onOpenTasks(reading.team, reading.name) }
    if (reading.held.groups.isEmpty()) Muted(words.text("person.held.empty"))
    reading.held.groups.forEach { group ->
        Text(group.projectTitle?.let { shownLabel(it) } ?: words.text("person.held.noProject"), Modifier.padding(top = 6.dp),
            style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        group.tasks.forEach { task ->
            Row(Modifier.fillMaxWidth().tappable(open), verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                Text(shownLabel(shortTitle(task.title)), Modifier.weight(1f), color = MaterialTheme.colorScheme.primary)
                Muted(words.text("tasks.states.${task.status}"))
            }
        }
    }
    if (reading.held.backlog > 0) {
        val key = if (reading.held.backlog == 1) "person.held.backlog.one" else "person.held.backlog.many"
        Row(Modifier.tappable(open).testTag("member-held-backlog"), verticalAlignment = Alignment.CenterVertically) {
            Text(words.text(key, "count" to reading.held.backlog, "team" to shownLabel(labelOf(chart, reading.team))), color = MaterialTheme.colorScheme.primary)
        }
    }
}

private fun labelOf(chart: OrganizationChart, team: String) = chart.units.find { it.id == team }?.label ?: team

@Composable
private fun Muted(text: String) = Text(text, color = MaterialTheme.colorScheme.onSurfaceVariant)
