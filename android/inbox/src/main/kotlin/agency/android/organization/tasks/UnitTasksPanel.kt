package agency.android.organization.tasks

import agency.android.client.reading.Reading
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

/** The tickets read of one org, in the shared Reading states: the client's answer, refused or failed included, is what is complete. */
internal typealias TasksReading = Reading<TasksRead, Nothing>

@Composable
internal fun UnitTasksPanel(chart: OrganizationChart, unit: String, reading: TasksReading,
    progress: agency.android.client.organization.progress.ProjectProgressReads? = null, reads: kotlin.coroutines.CoroutineContext = kotlinx.coroutines.Dispatchers.IO,
    assignee: String? = null, onRetry: () -> Unit) {
    val words = OrganizationWords.forLanguage(LocalConfiguration.current.locales[0].language)
    when (reading) {
        Reading.Loading -> Column(Modifier.testTag("tasks-loading"), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Text(words.text("tasks.loading"), color = MaterialTheme.colorScheme.onSurfaceVariant)
            repeat(5) { Box(Modifier.fillMaxWidth(if (it % 2 == 0) .85f else .6f).height(16.dp).background(MaterialTheme.colorScheme.surfaceVariant)) }
        }
        is Reading.Complete -> when (val result = reading.value) {
            TasksRead.Denied -> Unit
            is TasksRead.Failed -> TasksFailed(words, onRetry)
            is TasksRead.Ready -> TasksAnswer(chart, scopeTasks(chart, unit, result.answer), words, progress, reads, assignee)
        }
        // One org's answer has no parts, so neither comes; were one to, it is not the whole board, so no empty board is drawn of it.
        is Reading.Partial, is Reading.Unreadable -> TasksFailed(words, onRetry)
    }
}
@Composable
private fun TasksFailed(words: OrganizationWords, onRetry: () -> Unit) = Column {
    Text(words.text("readFailed"))
    TextButton(onRetry, Modifier.testTag("tasks-retry")) { Text(words.text("retry")) }
}

@Composable
private fun TasksAnswer(chart: OrganizationChart, data: ScopedTasks, words: OrganizationWords,
    progress: agency.android.client.organization.progress.ProjectProgressReads?, reads: kotlin.coroutines.CoroutineContext, assignee: String?) {
    var projects by remember { mutableStateOf(false) }
    var filters by remember { mutableStateOf(TaskFilters(assignee = assignee ?: "all")) }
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
                    FilterChip(projects, { projects = true }, shape = RoundedCornerShape(50), label = { Text(words.text("tasks.projects", "count" to listedProjects(data.projects).size)) })
                }
                TaskFilterChoices(data, projects, filters, { filters = it }, words)
                val tasks = filterTasks(data.tasks, filters)
                val selectedProjects = filterProjects(data.projects, filters)
                if ((if (projects) selectedProjects.isEmpty() else tasks.isEmpty()) && filters != TaskFilters()) {
                    Text(words.text("tasks.noMatch.text"))
                    TextButton({ filters = TaskFilters() }) { Text(words.text("tasks.noMatch.remove")) }
                } else if (projects) agency.android.organization.tasks.progress.ProjectsWithProgress(selectedProjects, chart,
                    data.teamIds.size > 1, data.teamIds, progress, reads, words)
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
