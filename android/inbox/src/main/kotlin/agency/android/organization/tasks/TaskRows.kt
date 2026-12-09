package agency.android.organization.tasks

import agency.android.client.organization.OrganizationChart
import agency.android.client.text.shownLabel
import agency.android.organization.OrganizationWords
import android.icu.text.ListFormatter
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.dp

@Composable
internal fun TaskGroups(tasks: List<ListedTask>, chart: OrganizationChart, showTeam: Boolean, words: OrganizationWords) {
    Column(Modifier.fillMaxWidth()) {
        taskGroups(tasks).forEach { (state, rows) -> key(state) {
            var open by remember { mutableStateOf(state != "done") }
            var count by remember { mutableIntStateOf(50) }
            HorizontalDivider()
            TextButton({ open = !open }, Modifier.fillMaxWidth().testTag("tasks-group-$state"), contentPadding = PaddingValues(4.dp)) {
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text(if (open) "▾" else "▸")
                    TaskMark(state, words)
                    Text(words.text("tasks.group.fold", "state" to words.text("tasks.states.$state"), "count" to rows.size))
                }
            }
            if (open) {
                rows.take(count).forEach { row -> TaskRow(row, chart, showTeam, words) }
                if (rows.size > count) TextButton({ count += 50 }, Modifier.testTag("tasks-more-$state")) {
                    Text(words.text("tasks.group.more", "count" to minOf(50, rows.size - count)))
                }
            }
        } }
    }
}
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun TaskRow(row: ListedTask, chart: OrganizationChart, showTeam: Boolean, words: OrganizationWords) {
    HorizontalDivider()
    BoxWithConstraints(Modifier.fillMaxWidth().padding(horizontal = 8.dp, vertical = 10.dp)) {
        val narrow = maxWidth < 700.dp
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            TaskPriority(row.item.priority, words)
            Text(shownLabel(row.item.ref), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            TaskMark(row.item.status, words)
            if (!narrow) Text(shownLabel(row.item.title), style = MaterialTheme.typography.bodyMedium)
            row.projectTitle?.let { TaskTag(shownLabel(it)) }
            if (showTeam) TaskTag(teamTag(chart, row.teams, words))
            row.item.pullRequests.forEach { TaskTag(words.text("tasks.row.pullRequest", "number" to it.number)) }
            TaskTag(row.item.assignee?.let(::shownLabel) ?: words.text("tasks.row.unassigned"))
            if (narrow) Text(shownLabel(row.item.title), Modifier.fillMaxWidth(), style = MaterialTheme.typography.bodyMedium)
        }
    }
}

/** The teams that list an item, named in the viewer's language: "Team Alpha", or "Team Alpha and Beta" for an item two teams list. */
@Composable
internal fun teamTag(chart: OrganizationChart, teams: List<String>, words: OrganizationWords): String {
    val language = LocalConfiguration.current.locales[0].language
    val names = teams.map { team -> shownLabel(chart.units.find { it.id == team }?.label ?: team) }
    return words.text("tasks.row.team", "name" to ListFormatter.getInstance(if (language == "en") java.util.Locale.UK else java.util.Locale.JAPANESE).format(names))
}

@Composable
private fun TaskTag(text: String) { Text(text, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant) }
