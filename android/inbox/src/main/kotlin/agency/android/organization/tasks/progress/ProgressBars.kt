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
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.*
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.draw.clipToBounds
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
 * Each project as one bar of its tasks: the dotted frame is all of them, the done ones fill it from the left, gray the ones done before
 * the last 24 hours and then one part for each window the node counted, the oldest first. Touching a part picks its window; touching the
 * ring of a stalled project picks the projects that stalled. A pick fades what is not in it and hides nothing.
 */
@Composable
internal fun ProgressBars(rows: List<ProgressRow>, answer: ProjectsProgress, isCut: Boolean, words: OrganizationWords) {
    var picked by remember(answer.windowHours) { mutableStateOf<Picked?>(null) }
    val names = windowNames(answer.windowHours, words)
    val reach = answer.windowHours.last()
    val pick: (Picked) -> Unit = { next -> picked = if (picked == next) null else next }
    Column(Modifier.fillMaxWidth().testTag("progress-bars"), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            PickedLine(rows, picked, names, words, Modifier.weight(1f))
            Ramp(names.size, reach, words)
            if (picked != null) TextButton({ picked = null }) { Text(words.text("progress.clear")) }
        }
        if (isCut) Text(words.text("progress.cut"), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        rows.forEach { row -> BarRow(row, names, reach, picked, pick, words) }
    }
}

@Composable
private fun PickedLine(rows: List<ProgressRow>, picked: Picked?, names: List<String>, words: OrganizationWords, modifier: Modifier) {
    val text = when (picked) {
        null -> words.counted("progress.projects", rows.size)
        Picked.Stalled -> words.counted("progress.pickedStalled", rows.count { it.isStalled }, "hours" to STALLED_HOURS)
        is Picked.Window -> {
            val (tasks, projects) = windowSum(rows, picked.index)
            words.text("progress.pickedDone.${if (tasks == 1) "one" else "many"}.${if (projects == 1) "one" else "many"}",
                "window" to names[picked.index], "tasks" to tasks, "projects" to projects)
        }
    }
    Text(text, modifier.semantics { if (picked != null) liveRegion = LiveRegionMode.Polite },
        style = if (picked == null) MaterialTheme.typography.bodyMedium else MaterialTheme.typography.titleSmall)
}

/** The gray of the tasks done before the last 24 hours. */
@Composable
private fun beforeColor(): Color = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = .3f)

/** The key of the shades: from how far back the answer reaches, oldest and darkest first, to now. */
@Composable
private fun Ramp(windows: Int, reach: Int, words: OrganizationWords) {
    Row(Modifier.clearAndSetSemantics {}, verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(3.dp)) {
        Box(Modifier.size(10.dp).background(beforeColor()))
        Text(words.text("progress.rampFrom", "hours" to reach), style = MaterialTheme.typography.labelSmall)
        (windows - 1 downTo 0).forEach { index -> Box(Modifier.size(10.dp).background(shadeOf(index, windows))) }
        Text(words.text("progress.rampTo"), style = MaterialTheme.typography.labelSmall)
    }
}

@Composable
private fun BarRow(row: ProgressRow, names: List<String>, reach: Int, picked: Picked?, pick: (Picked) -> Unit, words: OrganizationWords) {
    val muted = MaterialTheme.colorScheme.onSurfaceVariant
    Column(Modifier.fillMaxWidth().alpha(if (isInPicked(row, picked)) 1f else .4f).padding(vertical = 4.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Row(Modifier.weight(1f), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Ring(row.isStalled, picked == Picked.Stalled, { pick(Picked.Stalled) }, words)
                TaskPriority(row.priority, words)
                Text(shownLabel(row.title), Modifier.weight(1f, fill = false), style = MaterialTheme.typography.bodyMedium)
                Text(row.key.ref, style = MaterialTheme.typography.bodySmall, color = muted)
            }
            if (row.isRead) Text(words.text("progress.tasksCaption", "done" to row.bar.done, "total" to row.bar.whole), style = MaterialTheme.typography.bodySmall)
        }
        if (row.isRead) Bar(row, names, picked, pick, words, Modifier.fillMaxWidth())
        else Text(words.text("progress.teamUnread"), style = MaterialTheme.typography.bodySmall, color = muted)
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            if (row.isRead) Text(row.sinceSeconds?.let { words.text("progress.lastMove", "duration" to formatDuration(it, words)) }
                ?: words.text("progress.noMove", "hours" to reach),
                style = MaterialTheme.typography.bodySmall, color = if (row.isStalled) LocalInboxWarningColor.current else muted)
            Spacer(Modifier.weight(1f))
            Row(Modifier.clearAndSetSemantics { contentDescription = words.text("progress.waiting", "count" to row.waiting) },
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                Icon(painterResource(R.drawable.talk_clock), null, Modifier.size(16.dp), tint = muted)
                Text(row.waiting.toString(), style = MaterialTheme.typography.bodySmall, color = muted)
            }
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

/**
 * The project's tasks as one bar. The dotted frame is all of them; the done ones fill it from the left: gray the ones done before the last 24
 * hours, then one part for each window the node counted, the oldest first, in the colour of that window. Touching a part of a window picks it.
 * A node that does not count by window gives one striped part of the done tasks, in no window's colour, and nothing is said of the day.
 */
@Composable
private fun Bar(row: ProgressRow, names: List<String>, picked: Picked?, pick: (Picked) -> Unit, words: OrganizationWords, modifier: Modifier) {
    val bar = row.bar
    val title = shownLabel(row.title)
    val frame = MaterialTheme.colorScheme.outline
    val description = bar.byWindow?.let { words.text("progress.tasksOf", "title" to title, "done" to bar.done, "total" to bar.whole, "day" to it.sum()) }
        ?: words.text("progress.doneOf", "title" to title, "done" to bar.done, "total" to bar.whole)
    BoxWithConstraints(modifier.height(26.dp).testTag("progress-tasks").drawBehind {
        val edge = 1.dp.toPx()
        drawRoundRect(frame, Offset(edge, edge), Size(size.width - 2 * edge, size.height - 2 * edge), CornerRadius(13.dp.toPx()),
            Stroke(2.dp.toPx(), cap = StrokeCap.Round, pathEffect = PathEffect.dashPathEffect(floatArrayOf(1f, 5.dp.toPx()))))
    }.clip(RoundedCornerShape(13.dp)).semantics(mergeDescendants = false) { contentDescription = description }) {
        val full = maxWidth
        Row(Modifier.fillMaxHeight()) {
            if (bar.before > 0) {
                val before = Modifier.width(full * bar.before / bar.whole).fillMaxHeight()
                if (bar.byWindow == null) Box(before.testTag("progress-tasks-unsplit").hatched(beforeColor()))
                else Box(before.testTag("progress-tasks-before").background(beforeColor())
                    .semantics { contentDescription = words.counted("progress.doneBefore", bar.before) })
            }
            // The oldest window on the left, the most recent on the right.
            val byWindow = bar.byWindow ?: emptyList()
            byWindow.indices.reversed().filter { byWindow[it] > 0 }.forEach { index ->
                val isDim = picked is Picked.Window && picked.index != index
                Box(Modifier.width(full * byWindow[index] / bar.whole).fillMaxHeight().alpha(if (isDim) .35f else 1f)
                    .background(shadeOf(index, byWindow.size)).clickable(role = Role.Button) { pick(Picked.Window(index)) }
                    .semantics { contentDescription = words.counted("progress.doneSegment", byWindow[index], "window" to names[index]); selected = picked == Picked.Window(index) })
            }
        }
    }
}

/** Diagonal stripes in [color]: the part of the done tasks that no window is known for. */
private fun Modifier.hatched(color: Color): Modifier = clipToBounds().drawBehind {
    val step = 8.dp.toPx()
    var x = -size.height
    while (x < size.width) {
        drawLine(color, Offset(x, size.height), Offset(x + size.height, 0f), strokeWidth = 2.dp.toPx())
        x += step
    }
}
