package agency.android.organization.convergence

import agency.android.client.node.Failure
import agency.android.client.organization.convergence.*
import agency.android.client.reading.Reading
import agency.android.organization.OrganizationWords
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.time.Instant
import kotlin.coroutines.CoroutineContext

/**
 * Under an org's tree: which version of the org's definition each of its nodes holds against the newest, as the web draws it. Nothing is drawn for an org the
 * node does not show it for (a guest, a node without the capability, a refusal): the owner's alone. Until the node answers the lines are bars, never a version.
 */
@Composable
internal fun ConvergenceSection(source: ConvergenceReads, org: String, reads: CoroutineContext, words: OrganizationWords, now: () -> Instant = Instant::now) {
    var attempt by remember(source, org) { mutableIntStateOf(0) }
    val reading = rememberConvergenceReading(source, org, attempt, reads)
    val shown = reading as? Reading.Complete
    if (shown?.value == ConvergenceRead.Denied) return
    Column(Modifier.fillMaxWidth().padding(top = 16.dp, bottom = 8.dp).testTag("convergence-$org")) {
        HorizontalDivider(Modifier.padding(bottom = 8.dp))
        Text(words.text("convergence.title"), style = MaterialTheme.typography.titleSmall, modifier = Modifier.semantics { heading() })
        when (val result = shown?.value) {
            null -> ConvergenceLoading(words)
            is ConvergenceRead.Failed -> ConvergenceFailed(result.reason, words) { attempt++ }
            is ConvergenceRead.Ready -> {
                val locale = LocalConfiguration.current.locales[0]
                val view = remember(result.answer, words) { convergenceView(result.answer, now(), locale, words) }
                Text(view.newest, Modifier.padding(top = 4.dp, bottom = 8.dp).testTag("convergence-newest"), style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant)
                view.nodes.forEach { node -> NodeRow(node, words) }
            }
            ConvergenceRead.Denied -> Unit
        }
    }
}

@Composable
private fun NodeRow(node: NodeView, words: OrganizationWords) {
    val muted = MaterialTheme.colorScheme.onSurfaceVariant
    val ink = if (node.isLate) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurface
    val edge = if (node.isLate) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.outlineVariant
    Column(Modifier.fillMaxWidth().padding(vertical = 2.dp).drawBehind { drawLine(edge, Offset(1.dp.toPx(), 0f), Offset(1.dp.toPx(), size.height), 2.dp.toPx()) }
        .padding(start = 10.dp, top = 4.dp, bottom = 4.dp).testTag(if (node.isLate) "convergence-late" else "convergence-node")) {
        Text(buildLine(node, words), style = MaterialTheme.typography.bodyMedium)
        node.version?.let { version ->
            Text(listOfNotNull(version, node.tookAt).joinToString(" · "), style = MaterialTheme.typography.bodySmall, color = ink)
        }
        node.late?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = ink, fontWeight = FontWeight.SemiBold) }
        node.body?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = muted) }
        node.teams.forEach { team ->
            Text(androidx.compose.ui.text.buildAnnotatedString {
                pushStyle(androidx.compose.ui.text.SpanStyle(fontFamily = FontFamily.Monospace, fontSize = 12.sp)); append(team.id); pop()
                append(" "); append(team.state)
            }, style = MaterialTheme.typography.bodySmall, color = muted)
        }
    }
}

/** The label (the home node marked as this node) and its origin. */
private fun buildLine(node: NodeView, words: OrganizationWords) = androidx.compose.ui.text.buildAnnotatedString {
    pushStyle(androidx.compose.ui.text.SpanStyle(fontWeight = FontWeight.Bold)); append(node.label); pop()
    if (node.isHome) append(" (${words.text("convergence.thisNode")})")
    append("  "); pushStyle(androidx.compose.ui.text.SpanStyle(fontSize = 12.sp)); append(node.origin); pop()
}

/** Bars of the shape of the lines, until the node answers: no version stands in for one it has not given. */
@Composable
private fun ConvergenceLoading(words: OrganizationWords) {
    Column(Modifier.padding(top = 8.dp).testTag("convergence-loading").semantics {
        contentDescription = words.text("convergence.loading"); progressBarRangeInfo = ProgressBarRangeInfo.Indeterminate
    }, verticalArrangement = Arrangement.spacedBy(12.dp)) {
        listOf(160, 220, 200).forEach { width ->
            Box(Modifier.width(width.dp).height(12.dp).background(MaterialTheme.colorScheme.outlineVariant))
        }
    }
}

/** What went wrong in the web's words, and a button to read again; a sign-in that ended says so alone. */
@Composable
private fun ConvergenceFailed(reason: Failure, words: OrganizationWords, onRetry: () -> Unit) {
    val tail = if (reason == Failure.TRANSPORT) words.text("app.write.unreachable") else words.text("app.write.couldNotAnswer")
    Column(Modifier.padding(top = 4.dp).semantics { liveRegion = LiveRegionMode.Polite }) {
        Text(if (reason == Failure.NOT_ADMITTED) words.text("app.write.signInExpired")
            else words.text("convergence.failed", "tail" to tail), style = MaterialTheme.typography.bodySmall)
        TextButton(onRetry, Modifier.testTag("convergence-retry")) { Text(words.text("convergence.tryAgain")) }
    }
}
