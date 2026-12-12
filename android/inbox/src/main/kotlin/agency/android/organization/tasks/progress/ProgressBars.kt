package agency.android.organization.tasks.progress

import agency.android.client.organization.progress.ProjectsProgress
import agency.android.client.text.shownLabel
import agency.android.inbox.LocalInboxWarningColor
import agency.android.organization.tasks.TaskPriority
import agency.android.organization.OrganizationWords
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.*
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.painterResource
import agency.android.inbox.R
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.dp

/** A word with a count: the catalog gives it for 1 and for any other count. */
internal fun OrganizationWords.counted(key: String, count: Int, vararg values: Pair<String, Any>): String =
    text("$key.${if (count == 1) "one" else "many"}", "count" to count, *values)

/** The name of each window, the most recent first: "In the last hour", "1–3 hours ago", ... */
internal fun windowNames(windowHours: List<Int>, words: OrganizationWords): List<String> = spansOf(windowHours).map { (from, to) ->
    if (to == 1) words.text("progress.windows.lastHour") else words.text("progress.windows.between", "from" to from, "to" to to)
}

/** The colour of a window: the most recent brightest, the oldest darkest, as the web's shades. */
@Composable
private fun shadeOf(index: Int, windows: Int): Color {
    val flow = MaterialTheme.colorScheme.primary
    return if (windows <= 1) flow else lerp(flow, MaterialTheme.colorScheme.surfaceVariant, 0.55f * index / (windows - 1))
}

/**
 * Each project as one bar of its progress items over the windows the node counted, the oldest on the left and the most recent
 * on the right, drawn against the longest bar so that lengths compare. Touching a part of a bar picks its window; touching the
 * ring of a stalled project picks the projects that stalled. A pick fades what is not in it and hides nothing.
 */
@Composable
internal fun ProgressBars(rows: List<ProgressRow>, answer: ProjectsProgress, isCut: Boolean, words: OrganizationWords) {
    var picked by remember(answer.windowHours) { mutableStateOf<Picked?>(null) }
    val names = windowNames(answer.windowHours, words)
    val scale = scaleOf(rows)
    val reach = answer.windowHours.last()
    val pick: (Picked) -> Unit = { next -> picked = if (picked == next) null else next }
    Column(Modifier.fillMaxWidth().testTag("progress-bars"), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            PickedLine(rows, picked, names, words, Modifier.weight(1f))
            Ramp(names.size, reach, words)
            if (picked != null) TextButton({ picked = null }) { Text(words.text("progress.clear")) }
        }
        if (isCut) Text(words.text("progress.cut"), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        rows.forEach { row -> BarRow(row, scale, names, reach, picked, pick, words) }
    }
}

@Composable
private fun PickedLine(rows: List<ProgressRow>, picked: Picked?, names: List<String>, words: OrganizationWords, modifier: Modifier) {
    val text = when (picked) {
        null -> words.counted("progress.projects", rows.size)
        Picked.Stalled -> words.counted("progress.pickedStalled", rows.count { it.isStalled }, "hours" to STALLED_HOURS)
        is Picked.Window -> {
            val (items, projects) = windowSum(rows, picked.index)
            words.text("progress.picked.${if (items == 1) "one" else "many"}.${if (projects == 1) "one" else "many"}",
                "window" to names[picked.index], "items" to items, "projects" to projects)
        }
    }
    Text(text, modifier.semantics { if (picked != null) liveRegion = LiveRegionMode.Polite },
        style = if (picked == null) MaterialTheme.typography.bodyMedium else MaterialTheme.typography.titleSmall)
}

/** The key of the shades: from how far back the answer reaches, oldest and darkest first, to now. */
@Composable
private fun Ramp(windows: Int, reach: Int, words: OrganizationWords) {
    Row(Modifier.clearAndSetSemantics {}, verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(3.dp)) {
        Text(words.text("progress.rampFrom", "hours" to reach), style = MaterialTheme.typography.labelSmall)
        (windows - 1 downTo 0).forEach { index -> Box(Modifier.size(10.dp).background(shadeOf(index, windows))) }
        Text(words.text("progress.rampTo"), style = MaterialTheme.typography.labelSmall)
    }
}

@Composable
private fun BarRow(row: ProgressRow, scale: Int, names: List<String>, reach: Int, picked: Picked?, pick: (Picked) -> Unit, words: OrganizationWords) {
    val muted = MaterialTheme.colorScheme.onSurfaceVariant
    Column(Modifier.fillMaxWidth().alpha(if (isInPicked(row, picked)) 1f else .4f).padding(vertical = 4.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Ring(row.isStalled, picked == Picked.Stalled, { pick(Picked.Stalled) }, words)
            TaskPriority(row.priority, words)
            Text(shownLabel(row.title), Modifier.weight(1f, fill = false), style = MaterialTheme.typography.bodyMedium)
            Text(row.key.ref, style = MaterialTheme.typography.bodySmall, color = muted)
        }
        if (row.counts == null) Text(words.text("progress.teamUnread"), style = MaterialTheme.typography.bodySmall, color = muted)
        else Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Bar(row, row.counts, scale, names, picked, pick, words, Modifier.weight(1f))
            Text(row.total.toString(), style = MaterialTheme.typography.bodySmall)
            Text(row.sinceSeconds?.let { words.text("progress.lastMove", "duration" to formatDuration(it, words)) }
                ?: words.text("progress.noMove", "hours" to reach),
                style = MaterialTheme.typography.bodySmall, color = if (row.isStalled) LocalInboxWarningColor.current else muted)
        }
        TasksBar(row, words)
        Row(Modifier.clearAndSetSemantics { contentDescription = words.text("progress.waiting", "count" to row.waiting) },
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            Icon(painterResource(R.drawable.talk_clock), null, Modifier.size(16.dp), tint = muted)
            Text(row.waiting.toString(), style = MaterialTheme.typography.bodySmall, color = muted)
        }
    }
}

@Composable
private fun Ring(isStalled: Boolean, isPicked: Boolean, onPick: () -> Unit, words: OrganizationWords) {
    if (!isStalled) { Spacer(Modifier.size(20.dp)); return }
    val warning = LocalInboxWarningColor.current
    Box(Modifier.size(20.dp).border(2.dp, warning, CircleShape).background(if (isPicked) warning else Color.Transparent, CircleShape)
        .clickable(role = Role.Button, onClick = onPick)
        .semantics { contentDescription = words.text("progress.stalled", "hours" to STALLED_HOURS); selected = isPicked })
}

@Composable
private fun Bar(row: ProgressRow, counts: List<Int>, scale: Int, names: List<String>, picked: Picked?, pick: (Picked) -> Unit,
    words: OrganizationWords, modifier: Modifier) {
    val title = shownLabel(row.title)
    if (row.total == 0) {
        val track = MaterialTheme.colorScheme.outline
        Canvas(modifier.height(18.dp).semantics { contentDescription = words.counted("progress.bar", 0, "title" to title) }) {
            drawRect(track, style = Stroke(1.dp.toPx(), pathEffect = PathEffect.dashPathEffect(floatArrayOf(6f, 4f))))
        }
        return
    }
    BoxWithConstraints(modifier.semantics(mergeDescendants = false) { contentDescription = words.counted("progress.bar", row.total, "title" to title) }) {
        val full = maxWidth
        Row(Modifier.height(18.dp)) {
            // The oldest window on the left, the most recent on the right, each as long as its share of the longest bar.
            counts.indices.reversed().filter { counts[it] > 0 }.forEach { index ->
                val isDim = picked is Picked.Window && picked.index != index
                Box(Modifier.width(full * counts[index] / scale).fillMaxHeight().alpha(if (isDim) .35f else 1f)
                    .background(shadeOf(index, counts.size)).clickable(role = Role.Button) { pick(Picked.Window(index)) }
                    .semantics { contentDescription = words.counted("progress.segment", counts[index], "window" to names[index]); selected = picked == Picked.Window(index) })
            }
        }
    }
}

/**
 * The project's tasks as one bar under its items: the outline is all of them, the gray part the ones done before the last 24
 * hours, the colour the ones done in them. Nothing is drawn for a team whose progress was not read, nor for a project with no tasks.
 */
@Composable
private fun TasksBar(row: ProgressRow, words: OrganizationWords) {
    val inDay = row.doneIn24Hours ?: return
    if (row.tasksTotal == 0) return
    val parts = taskParts(row.tasksDone, row.tasksTotal, inDay)
    val shape = RoundedCornerShape(4.dp)
    val description = words.text("progress.tasksOf", "title" to shownLabel(row.title), "done" to row.tasksDone, "total" to parts.whole, "day" to parts.day)
    Row(Modifier.fillMaxWidth().testTag("progress-tasks").clearAndSetSemantics {
        contentDescription = description
        progressBarRangeInfo = ProgressBarRangeInfo(row.tasksDone.toFloat(), 0f..parts.whole.toFloat())
    }, verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        BoxWithConstraints(Modifier.weight(1f).height(8.dp).clip(shape).border(1.dp, MaterialTheme.colorScheme.outline, shape)) {
            val full = maxWidth
            Row(Modifier.fillMaxHeight()) {
                Box(Modifier.width(full * parts.before / parts.whole).fillMaxHeight().testTag("progress-tasks-before")
                    .background(MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = .55f)))
                Box(Modifier.width(full * parts.day / parts.whole).fillMaxHeight().testTag("progress-tasks-day").background(MaterialTheme.colorScheme.primary))
            }
        }
        Text(words.text("progress.tasksDone", "done" to row.tasksDone, "total" to parts.whole, "day" to parts.day),
            style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}
