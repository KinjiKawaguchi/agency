package agency.android.organization.tasks

import agency.android.client.text.shownLabel
import agency.android.organization.OrganizationWords
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import agency.android.inbox.R
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun TaskFilterChoices(data: ScopedTasks, projects: Boolean, filter: TaskFilters,
    change: (TaskFilters) -> Unit, words: OrganizationWords) {
    var open by remember { mutableStateOf(false) }
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        IconButton({ open = !open }, Modifier.size(44.dp).testTag("tasks-filters").semantics { stateDescription = if (open) words.text("tasks.filters.label") else "" }) {
            Icon(painterResource(R.drawable.talk_filter), words.text("tasks.filters.label"), Modifier.size(20.dp))
        }
        if (open) {
            ChoiceRow(words.text("tasks.filters.priority"), listOf("highest", "high", "medium", "low", "deferred", "none"), filter.priority,
                { words.text("tasks.priorities.$it") }, { change(filter.copy(priority = if (filter.priority == it) "all" else it)) })
            val names = if (projects) listedProjects(data.projects).mapNotNull { it.project.item.assignee } else data.tasks.mapNotNull { it.item.assignee }
            ChoiceRow(words.text("tasks.filters.assignee"), listOf("none") + names.distinct(), filter.assignee,
                { if (it == "none") words.text("tasks.filters.unassigned") else shownLabel(it) },
                { change(filter.copy(assignee = if (filter.assignee == it) "all" else it)) })
            Text(words.text("tasks.filters.project"), style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                if (!projects) FilterChip(filter.noProject, { change(filter.copy(noProject = !filter.noProject, project = null)) },
                    shape = RoundedCornerShape(50), label = { Text(words.text("tasks.filters.noProject")) })
                data.projects.forEach { project ->
                    val key = TaskKey(project.team, project.project.item.ref)
                    FilterChip(filter.project == key, { change(filter.copy(project = if (filter.project == key) null else key, noProject = false)) },
                        shape = RoundedCornerShape(50), label = { Text(shownLabel(project.project.item.title)) })
                }
            }
        }
        if (!open && filter != TaskFilters()) FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            if (filter.priority != "all") InputChip(true, { change(filter.copy(priority = "all")) }, label = { Text(words.text("tasks.priorities.${filter.priority}")) })
            if (filter.assignee != "all") InputChip(true, { change(filter.copy(assignee = "all")) }, label = { Text(if (filter.assignee == "none") words.text("tasks.filters.unassigned") else shownLabel(filter.assignee)) })
            if (filter.project != null || filter.noProject) InputChip(true, { change(filter.copy(project = null, noProject = false)) }, label = {
                Text(if (filter.noProject) words.text("tasks.filters.noProject") else shownLabel(data.projects.firstOrNull {
                    TaskKey(it.team, it.project.item.ref) == filter.project }?.project?.item?.title ?: filter.project!!.ref))
            })
        }
        if (filter != TaskFilters()) TextButton({ change(TaskFilters()) }, contentPadding = PaddingValues(0.dp)) {
            Text(words.text("tasks.filters.remove"))
        }
    }
}
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ChoiceRow(label: String, choices: List<String>, selected: String, word: (String) -> String, choose: (String) -> Unit) {
    Text(label, style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
    FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        choices.forEach { choice -> FilterChip(selected == choice, { choose(choice) }, shape = RoundedCornerShape(50), label = { Text(word(choice)) }) }
    }
}
