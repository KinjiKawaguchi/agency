package agency.android.organization.tasks

import agency.android.client.organization.OrganizationChart
import agency.android.client.text.shownLabel
import agency.android.organization.OrganizationWords
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.*
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.dp

/** Project/lead/progress columns stack when the content area is narrower than 700 dp. */
@Composable
internal fun ProjectRows(projects: List<ListedProject>, chart: OrganizationChart, showTeam: Boolean, words: OrganizationWords) {
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val wide = maxWidth >= 700.dp
        Column(Modifier.fillMaxWidth()) {
            HorizontalDivider()
            if (wide) Row(Modifier.padding(vertical = 8.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                listOf("project" to 3f, "owner" to 2f, "done" to 2f).forEach { (key, weight) ->
                    Text(words.text("tasks.projectHeads.$key"), Modifier.weight(weight), style = MaterialTheme.typography.labelSmall)
                }
            }
            projects.forEach { project ->
                HorizontalDivider()
                if (wide) Row(Modifier.padding(vertical = 12.dp), horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
                    Box(Modifier.weight(3f)) { ProjectTitle(project, words) }
                    Box(Modifier.weight(2f)) { ProjectOwner(project, chart, showTeam, words) }
                    Box(Modifier.weight(2f)) { ProjectProgress(project, words) }
                } else Column(Modifier.padding(vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    ProjectTitle(project, words)
                    ProjectOwner(project, chart, showTeam, words)
                    ProjectProgress(project, words)
                }
            }
        }
    }
}
@Composable
private fun ProjectTitle(project: ListedProject, words: OrganizationWords) {
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
        TaskMark(project.project.item.status, words)
        Text(shownLabel(project.project.item.title), style = MaterialTheme.typography.bodyMedium)
    }
}
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ProjectOwner(project: ListedProject, chart: OrganizationChart, showTeam: Boolean, words: OrganizationWords) {
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        TaskPriority(project.project.item.priority, words)
        Text(project.project.item.assignee?.let(::shownLabel) ?: words.text("tasks.row.unassigned"), style = MaterialTheme.typography.bodySmall)
        if (showTeam) Text(words.text("tasks.row.team", "name" to shownLabel(chart.units.find { it.id == project.team }?.label ?: project.team)), style = MaterialTheme.typography.bodySmall)
    }
}
@Composable
private fun ProjectProgress(project: ListedProject, words: OrganizationWords) {
    val done = project.project.children.count { it.status == "done" }
    val total = project.project.children.size
    val ink = MaterialTheme.colorScheme.onSurfaceVariant
    val border = MaterialTheme.colorScheme.outline
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Canvas(Modifier.fillMaxWidth().height(10.dp).semantics {
            contentDescription = words.text("tasks.progressOf", "title" to shownLabel(project.project.item.title))
            progressBarRangeInfo = ProgressBarRangeInfo(done.toFloat(), 0f..maxOf(1, total).toFloat())
        }) {
            drawRect(border, style = Stroke(1.dp.toPx()))
            if (total > 0) drawRect(ink, size = Size(size.width * done / total, size.height))
            for (quarter in 1..3) drawLine(border, Offset(size.width * quarter / 4, 0f), Offset(size.width * quarter / 4, size.height), 1.dp.toPx())
        }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text("0", style = MaterialTheme.typography.bodySmall)
            Text(words.text("tasks.progress", "done" to done, "total" to total), style = MaterialTheme.typography.bodySmall)
        }
    }
}
