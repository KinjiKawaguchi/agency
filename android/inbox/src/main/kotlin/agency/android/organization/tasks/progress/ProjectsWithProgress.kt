package agency.android.organization.tasks.progress

import agency.android.client.organization.OrganizationChart
import agency.android.client.organization.progress.*
import agency.android.client.reading.Reading
import agency.android.client.text.shownLabel
import agency.android.organization.OrganizationWords
import agency.android.organization.tasks.ListedProject
import agency.android.organization.tasks.ProjectRows
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.dp
import kotlin.coroutines.CoroutineContext

/**
 * The Projects view as bars of how far each project moved (#3155), where the node counts progress for the owner. A node that
 * does not, or a viewer it is not for, gets the project rows as they are without it: no empty strip stands where the bars would be.
 */
@Composable
internal fun ProjectsWithProgress(projects: List<ListedProject>, chart: OrganizationChart, showTeam: Boolean, teams: List<String>,
    source: ProjectProgressReads?, reads: CoroutineContext, words: OrganizationWords) {
    var attempt by remember(source, chart.org) { mutableIntStateOf(0) }
    when (val reading = rememberProgressReading(source, chart.org, attempt, reads)) {
        Reading.Loading -> ProgressSkeleton(projects, words)
        is Reading.Complete -> when (val result = reading.value) {
            ProgressRead.Denied -> ProjectRows(projects, chart, showTeam, words)
            is ProgressRead.Failed -> ProgressFailed(words) { attempt++ }
            is ProgressRead.Ready -> {
                val rows = remember(projects, result.answer) { progressRows(projects, result.answer) }
                ProgressBars(rows, result.answer, result.answer.cut.any { it in teams }, words)
            }
        }
        // One org's answer has no parts, so neither comes; were one to, it is not the whole, so no bar is drawn of it.
        is Reading.Partial, is Reading.Unreadable -> ProgressFailed(words) { attempt++ }
    }
}

/** The rows while the node is asked: the names, which the tickets already gave, and a bar's place where the counts will be. */
@Composable
private fun ProgressSkeleton(projects: List<ListedProject>, words: OrganizationWords) {
    Column(Modifier.fillMaxWidth().testTag("progress-loading").semantics { contentDescription = words.text("progress.label") },
        verticalArrangement = Arrangement.spacedBy(12.dp)) {
        projects.forEach { project ->
            Text(shownLabel(project.project.item.title), style = MaterialTheme.typography.bodyMedium)
            Box(Modifier.fillMaxWidth(.7f).height(14.dp).background(MaterialTheme.colorScheme.surfaceVariant))
        }
    }
}

@Composable
private fun ProgressFailed(words: OrganizationWords, onRetry: () -> Unit) {
    Column(Modifier.semantics { liveRegion = LiveRegionMode.Polite }) {
        Text(words.text("progress.failed"))
        TextButton(onRetry, Modifier.testTag("progress-retry")) { Text(words.text("progress.reload")) }
    }
}
