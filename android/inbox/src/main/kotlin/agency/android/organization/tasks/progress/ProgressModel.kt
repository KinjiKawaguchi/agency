package agency.android.organization.tasks.progress

import agency.android.client.organization.progress.ProjectsProgress
import agency.android.organization.tasks.ListedProject
import agency.android.organization.tasks.TaskKey
import java.time.Instant

// What the bars of the projects say, as the web's progressModel: each project of the Projects view with how far it moved in
// the windows the node counted, joined by team and item reference. Nothing here counts progress; the node did.

/** How long a project may go without a progress item before its row says so. The node gives the windows but not this. */
internal const val STALLED_HOURS = 3
private const val HOUR_SECONDS = 3600L

internal data class ProgressRow(
    val key: TaskKey,
    val title: String,
    /** Whether the node's progress of the project's team was read; a team that was not read has no last move and no split of its done tasks. */
    val isRead: Boolean,
    /** How long ago the last item was, by the node's clock; null when there was none in the windows, or the team was not read. */
    val sinceSeconds: Long?,
    /** Read, and nothing for `STALLED_HOURS` or more. */
    val isStalled: Boolean,
    /** The open pull requests of the project and its tasks, each once. */
    val waiting: Int,
    /** The project's tasks as the one bar: all of them, the done ones, and when each became done. */
    val bar: TaskBar,
    /** The priority the node gave the project (its epic's effective priority), as the tasks list shows it; null when it gave none. */
    val priority: String?,
)

/**
 * A project's tasks as the parts of its one bar: the frame is all of them, the done ones fill it from the left. [byWindow] is the done
 * tasks that became done in each window, the most recent first, held to [done]; null when the node gave none (a team not read, or a
 * node that does not list `projectDoneWindows`), which is not zeros. [before] is the done tasks that became done before the windows
 * (gray), and every done task when there is no split.
 */
internal data class TaskBar(val whole: Int, val done: Int, val byWindow: List<Int>?, val before: Int)

/**
 * The bar of a project's tasks. The node's counts and the tickets are read at different times, so the counts are taken from the most
 * recent window back and held to the tasks the tickets say are done: a count above them draws as all of the done tasks, and the rest of
 * the done tasks are the ones before the windows.
 */
internal fun taskBarOf(done: Int, total: Int, doneCounts: List<Int>?): TaskBar {
    if (doneCounts == null) return TaskBar(total, done, null, done)
    var left = done
    val held = doneCounts.map { counted -> minOf(counted, left).also { left -= it } }
    return TaskBar(total, done, held, left)
}

/** What the owner picked on the bars: one window, or the projects that stalled. */
internal sealed interface Picked {
    data class Window(val index: Int) : Picked
    data object Stalled : Picked
}

/**
 * The rows, in the order the owner reads them: the projects that moved, the most recent first, then the others in the order
 * of the Projects view. A project the answer does not list moved in none of the windows: the node lists only the ones that did.
 */
internal fun progressRows(projects: List<ListedProject>, answer: ProjectsProgress): List<ProgressRow> {
    val unread = answer.unavailable.toSet()
    // A node that does not list `projectDoneWindows` gives no tasks done by window for any project: then no row has a split, since a 0 for a project it does not list would be a guess.
    val isSplit = answer.projects.all { it.doneCounts != null }
    val moved = answer.projects.associateBy { TaskKey(it.team, it.project) }
    val generated = Instant.parse(answer.generatedAt).epochSecond
    val rows = projects.map { listed ->
        val key = TaskKey(listed.team, listed.project.item.ref)
        // A project that several teams list is read when any of them was, and has the counts of the first of them, in the unit's order, whose answer lists it.
        val readBy = listed.teams.filter { it !in unread }
        val found = readBy.firstNotNullOfOrNull { moved[TaskKey(it, listed.project.item.ref)] }
        val isRead = readBy.isNotEmpty()
        val since = found?.let { maxOf(0L, generated - Instant.parse(it.lastAt).epochSecond) }
        // A project the node does not list had no item in any window, so no task became done in them: its zeros are the node's answer, not a stand-in.
        val doneCounts = if (!isRead || !isSplit) null else found?.doneCounts ?: answer.windowHours.map { 0 }
        ProgressRow(key, listed.project.item.title, isRead, since, isRead && (since == null || since >= STALLED_HOURS * HOUR_SECONDS), waiting(listed),
            taskBarOf(listed.project.children.count { it.status == "done" }, listed.project.children.size, doneCounts), listed.project.item.priority)
    }
    // A stable sort: rows that did not move keep the order of the Projects view.
    return rows.sortedBy { it.sinceSeconds ?: Long.MAX_VALUE }
}

private fun waiting(listed: ListedProject): Int =
    (listOf(listed.project.item) + listed.project.children).flatMap { item -> item.pullRequests.map { it.repo to it.number } }.toSet().size

/** Whether a row is in what was picked: it has tasks done in the picked window, or it stalled. Everything is in when nothing is picked. */
internal fun isInPicked(row: ProgressRow, picked: Picked?): Boolean = when (picked) {
    null -> true
    Picked.Stalled -> row.isStalled
    // A row with no split has no tasks done by window, so it is not in a picked window.
    is Picked.Window -> (row.bar.byWindow?.get(picked.index) ?: 0) > 0
}

/** What a picked window holds over the rows: the tasks done in it and the projects that have any. A row with no split adds nothing. */
internal fun windowSum(rows: List<ProgressRow>, index: Int): Pair<Int, Int> {
    val inWindow = rows.map { it.bar.byWindow?.get(index) ?: 0 }
    return inWindow.sum() to inWindow.count { it > 0 }
}

/** The windows as spans of hours before the answer, the most recent first: 0 to 1, 1 to 3, ... from the ends the node gave. */
internal fun spansOf(windowHours: List<Int>): List<Pair<Int, Int>> =
    windowHours.mapIndexed { index, end -> (if (index == 0) 0 else windowHours[index - 1]) to end }
