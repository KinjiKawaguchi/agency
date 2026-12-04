package agency.android.organization.tasks

import agency.android.client.organization.OrganizationChart
import agency.android.client.organization.tasks.*
import agency.android.client.text.shownLabel
import agency.android.inbox.LocalInboxWarningColor
import agency.android.organization.OrganizationWords
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.dp

internal sealed interface TasksReading {
    data object Loading : TasksReading
    data class Answer(val read: TasksRead) : TasksReading
}
@Composable
internal fun UnitTasksPanel(chart: OrganizationChart, unit: String, reading: TasksReading, onRetry: () -> Unit) {
    val words = OrganizationWords.forLanguage(LocalConfiguration.current.locales[0].language)
    when (reading) {
        TasksReading.Loading -> Column(Modifier.testTag("tasks-loading"), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Text(words.text("tasks.loading"), color = MaterialTheme.colorScheme.onSurfaceVariant)
            repeat(5) { Box(Modifier.fillMaxWidth(if (it % 2 == 0) .85f else .6f).height(16.dp).background(MaterialTheme.colorScheme.surfaceVariant)) }
        }
        is TasksReading.Answer -> when (val result = reading.read) {
            TasksRead.Denied -> Unit
            is TasksRead.Failed -> Column {
                Text(words.text("readFailed"))
                TextButton(onRetry, Modifier.testTag("tasks-retry")) { Text(words.text("retry")) }
            }
            is TasksRead.Ready -> TasksAnswer(chart, scopeTasks(chart, unit, result.answer), words)
        }
    }
}
@Composable
private fun TasksAnswer(chart: OrganizationChart, data: ScopedTasks, words: OrganizationWords) {
    var projects by remember { mutableStateOf(false) }
    var filters by remember { mutableStateOf(TaskFilters()) }
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(14.dp)) {
        if (data.missing.isNotEmpty()) Row(Modifier.fillMaxWidth().height(IntrinsicSize.Min)) {
            Spacer(Modifier.width(3.dp).fillMaxHeight().background(LocalInboxWarningColor.current))
            Column(Modifier.padding(start = 12.dp).semantics { liveRegion = LiveRegionMode.Polite }) {
                Text(words.text("tasks.teamsMissing"), color = LocalInboxWarningColor.current)
                data.missing.forEach { missing ->
                    Text(words.text(if (missing.named) "tasks.missing" else "tasks.notNamed", "team" to
                        shownLabel(chart.units.find { it.id == missing.team }?.label ?: missing.team)), color = LocalInboxWarningColor.current)
                }
            }
        }
        when {
            !data.hasTeams -> TasksEmpty("noTeam", words)
            data.tasks.isEmpty() && data.projects.isEmpty() -> if (data.missing.isEmpty()) TasksEmpty("empty", words)
            else -> {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    FilterChip(!projects, { projects = false }, shape = RoundedCornerShape(50), label = { Text(words.text("tasks.tasks", "count" to data.tasks.count { it.item.status != "done" })) })
                    FilterChip(projects, { projects = true }, shape = RoundedCornerShape(50), label = { Text(words.text("tasks.projects", "count" to data.projects.size)) })
                }
                TaskFilterChoices(data, projects, filters, { filters = it }, words)
                val tasks = filterTasks(data.tasks, filters)
                val selectedProjects = filterProjects(data.projects, filters)
                if ((if (projects) selectedProjects.isEmpty() else tasks.isEmpty()) && filters != TaskFilters()) {
                    Text(words.text("tasks.noMatch.text"))
                    TextButton({ filters = TaskFilters() }) { Text(words.text("tasks.noMatch.remove")) }
                } else if (projects) ProjectRows(selectedProjects, chart, data.teamIds.size > 1, words)
                else TaskGroups(tasks, chart, data.teamIds.size > 1, words)
            }
        }
    }
}
@Composable
private fun TasksEmpty(key: String, words: OrganizationWords) {
    Text(words.text("tasks.$key.title"), style = MaterialTheme.typography.titleMedium)
    Text(words.text("tasks.$key.text"), color = MaterialTheme.colorScheme.onSurfaceVariant)
}
