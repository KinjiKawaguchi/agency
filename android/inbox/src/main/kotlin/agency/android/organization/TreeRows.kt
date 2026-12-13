package agency.android.organization

import agency.android.client.organization.convergence.ConvergenceReads
import agency.android.client.reading.*
import agency.android.organization.convergence.ConvergenceSection
import kotlin.coroutines.CoroutineContext

import agency.android.client.organization.ChartRead
import agency.android.client.text.shownLabel
import androidx.compose.foundation.background
import androidx.compose.foundation.Canvas
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp

@Composable
internal fun TreeLineView(line: TreeLine, words: OrganizationWords, readingDepth: Int,
    onRetry: (String?) -> Unit, onSelect: ((String, String) -> Unit)?, marks: Map<String, Set<String>>,
    convergence: ConvergenceReads?, reads: CoroutineContext, onFold: (TreePosition) -> Unit, onMore: (TreePosition) -> Unit) {
    when (line) {
        is TreeLine.Header -> Column(Modifier.padding(top = 12.dp, bottom = 8.dp)) {
            Text(shownLabel(line.org.label), style = MaterialTheme.typography.titleMedium, modifier = Modifier.semantics { heading() })
            HorizontalDivider(Modifier.padding(top = 8.dp))
        }
        is TreeLine.Notice -> TreeNotice(line, words) { onRetry(line.org.id) }
        is TreeLine.Convergence -> convergence?.let { ConvergenceSection(it, line.org.id, reads, words) }
        is TreeLine.Node -> TreeUnitRow(line, words, readingDepth, onSelect, onFold, line.unit.id in marks[line.org.id].orEmpty())
        is TreeLine.More -> TextButton(onClick = { onMore(TreePosition(line.org.id, line.row.parent)) },
            modifier = Modifier.padding(start = indentFor(line.row.depth, readingDepth).dp)) {
            Text(words.text("showMore", "shown" to minOf(CHILD_PAGE, line.row.remaining), "rest" to line.row.remaining))
        }
    }
}

@Composable
private fun TreeUnitRow(line: TreeLine.Node, words: OrganizationWords, readingDepth: Int,
    onSelect: ((String, String) -> Unit)?, onFold: (TreePosition) -> Unit, isMarked: Boolean) {
    val label = shownLabel(line.unit.label)
    Row(Modifier.fillMaxWidth().padding(start = indentFor(line.row.depth, readingDepth).dp).heightIn(min = 44.dp),
        verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.width(1.dp).height(44.dp).background(MaterialTheme.colorScheme.outlineVariant))
        if (line.row.hasChildren) {
            Box(Modifier.size(44.dp).semantics { contentDescription = words.text(if (line.row.open) "fold" else "unfold", "name" to label) }
                .clickable(role = Role.Button) { onFold(TreePosition(line.org.id, line.unit.id)) }, contentAlignment = Alignment.Center) {
                val ink = MaterialTheme.colorScheme.onSurfaceVariant
                Canvas(Modifier.size(20.dp).rotate(if (line.row.open) 90f else 0f)) {
                    drawLine(ink, Offset(size.width * .35f, size.height * .25f),
                        Offset(size.width * .65f, size.height * .5f), 1.5.dp.toPx(), StrokeCap.Round)
                    drawLine(ink, Offset(size.width * .65f, size.height * .5f),
                        Offset(size.width * .35f, size.height * .75f), 1.5.dp.toPx(), StrokeCap.Round)
                }
            }
        } else Spacer(Modifier.width(44.dp))
        if (onSelect == null) Row(Modifier.weight(1f).padding(horizontal = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            TreeUnitName(line, words, label, isMarked)
        } else TextButton(onClick = { onSelect(line.org.id, line.unit.id) }, modifier = Modifier.weight(1f),
            contentPadding = PaddingValues(horizontal = 8.dp)) { TreeUnitName(line, words, label, isMarked) }
    }
}

@Composable
private fun RowScope.TreeUnitName(line: TreeLine.Node, words: OrganizationWords, label: String, isMarked: Boolean) {
    Text(label, Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
    // The amber 「!」 of a unit with a rule that is not kept, when the node says to mark it: nothing opens from it, and its name says what it is.
    if (isMarked) Text("!", Modifier.padding(horizontal = 6.dp).testTag("tree-mark-${line.unit.id}").semantics { contentDescription = words.text("plugins.mark.label") },
        color = agency.android.inbox.item.explanation.toneStyle(agency.android.client.inbox.explanation.Tone.WARN).color, fontWeight = androidx.compose.ui.text.font.FontWeight.Bold)
    if (line.row.depth >= 4) Text(words.text("level", "count" to line.row.depth + 1),
        style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
}

@Composable
private fun TreeNotice(line: TreeLine.Notice, words: OrganizationWords, onRetry: () -> Unit) {
    Column(Modifier.padding(vertical = 8.dp)) {
        when (val state = line.read) {
            Reading.Loading -> TreeLoading(words, "org-loading-${line.org.id}")
            is Reading.Partial -> when (state.readSoFar) {
                is ChartRead.Ready -> TreeEmpty(words)
                ChartRead.Unsupported -> { Text(words.text("oldNode.title")); Text(words.text("oldNode.text")) }
                is ChartRead.Failed -> TreeFailure(words, onRetry)
                ChartRead.Denied -> Unit
            }
            is Reading.Unreadable -> TreeFailure(words, onRetry)
            is Reading.Complete -> when (state.value) {
                is ChartRead.Ready -> TreeEmpty(words)
                ChartRead.Unsupported -> { Text(words.text("oldNode.title")); Text(words.text("oldNode.text")) }
                is ChartRead.Failed -> TreeFailure(words, onRetry)
                ChartRead.Denied -> Unit
            }
        }
    }
}

@Composable
internal fun TreeEmpty(words: OrganizationWords) {
    Text(words.text("empty.title"), style = MaterialTheme.typography.titleSmall)
    Text(words.text("empty.text"), color = MaterialTheme.colorScheme.onSurfaceVariant)
}

@Composable
internal fun TreeFailure(words: OrganizationWords, retry: () -> Unit) {
    Text(words.text("readFailed"), color = MaterialTheme.colorScheme.onSurfaceVariant)
    TextButton(onClick = retry) { Text(words.text("retry")) }
}

@Composable
internal fun TreeLoading(words: OrganizationWords, tag: String) {
    Column(Modifier.testTag(tag).semantics {
        contentDescription = words.text("loading"); progressBarRangeInfo = ProgressBarRangeInfo.Indeterminate
    }, verticalArrangement = Arrangement.spacedBy(24.dp)) {
        listOf(0, 1, 2, 1, 2).forEach { depth ->
            Box(Modifier.padding(start = (depth * 16).dp).width(120.dp).height(12.dp)
                .background(MaterialTheme.colorScheme.outlineVariant))
        }
    }
}

@Composable
internal fun TreeAncestors(line: TreeLine, words: OrganizationWords, onOpen: (String) -> Unit) {
    val stack = line.ancestors()
    if (stack.shown.isEmpty()) return
    Column(Modifier.fillMaxWidth().background(MaterialTheme.colorScheme.background).padding(horizontal = 16.dp)
        .testTag("org-ancestors").semantics { contentDescription = words.text("above") }) {
        if (stack.hidden.isNotEmpty()) TextButton(onClick = { onOpen(stack.hidden.last().id) }) {
            Text(words.text(if (stack.hidden.size == 1) "moreAbove.one" else "moreAbove.many", "count" to stack.hidden.size))
        }
        stack.shown.forEachIndexed { index, unit ->
            TextButton(onClick = { onOpen(unit.id) }, modifier = Modifier.padding(start = (index * 10).dp).height(44.dp)) {
                Text(shownLabel(unit.label), maxLines = 1, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.bodySmall)
            }
        }
        HorizontalDivider()
    }
}
