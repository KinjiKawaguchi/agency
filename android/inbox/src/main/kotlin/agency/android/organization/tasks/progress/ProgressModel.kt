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
    /** One count for each window, the most recent first; null when its team's progress could not be read. */
    val counts: List<Int>?,
    val total: Int,
    /** How long ago the last item was, by the node's clock; null when there was none in the windows, or the team was not read. */
    val sinceSeconds: Long?,
    /** Read, and nothing for `STALLED_HOURS` or more. */
    val isStalled: Boolean,
    /** The open pull requests of the project and its tasks, each once. */
    val waiting: Int,
    /** The tasks of the project that are done and all of them, as the tickets give them. */
    val tasksDone: Int,
    val tasksTotal: Int,
    /** The tasks that became done in the 24 hours, as the node gave them; null when its team's progress could not be read. */
    val doneIn24Hours: Int?,
    /** The priority the node gave the project (its epic's effective priority), as the tasks list shows it; null when it gave none. */
    val priority: String?,
)

/** A project's tasks as the parts of one bar: the ones done before the last 24 hours, the ones done in it, the rest, and the whole. */
internal data class TaskParts(val before: Int, val day: Int, val rest: Int, val whole: Int)

/**
 * The two answers are read at different times, so the part in the day is held to the tasks that are done, and the whole to at
 * least the tasks that are done: neither lets the bar draw more than the tickets say.
 */
internal fun taskParts(done: Int, total: Int, inDay: Int): TaskParts {
    val day = minOf(inDay, done)
    val whole = maxOf(total, done)
    return TaskParts(done - day, day, whole - done, whole)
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
    // A node of an older release gives no count of the tasks done in the day for any project: then no row has one, since a 0 for a project it does not list would be a guess.
    val isDayCounted = answer.projects.all { it.doneIn24Hours != null }
    val moved = answer.projects.associateBy { TaskKey(it.team, it.project) }
    val generated = Instant.parse(answer.generatedAt).epochSecond
    val rows = projects.map { listed ->
        val key = TaskKey(listed.team, listed.project.item.ref)
        // A project that several teams list is read when any of them was, and has the counts of the first of them, in the unit's order, whose answer lists it.
        val readBy = listed.teams.filter { it !in unread }
        val found = readBy.firstNotNullOfOrNull { moved[TaskKey(it, listed.project.item.ref)] }
        val isRead = readBy.isNotEmpty()
        // A project the node does not list had no item in any window: its zeros are the node's answer, not a stand-in.
        val counts = if (!isRead) null else found?.counts ?: answer.windowHours.map { 0 }
        val since = found?.let { maxOf(0L, generated - Instant.parse(it.lastAt).epochSecond) }
        // A project the node does not list had no task become done in the window either: its 0 is the node's answer.
        val inDay = if (!isRead || !isDayCounted) null else found?.doneIn24Hours ?: 0
        ProgressRow(key, listed.project.item.title, counts, counts?.sum() ?: 0, since,
            isRead && (since == null || since >= STALLED_HOURS * HOUR_SECONDS), waiting(listed),
            listed.project.children.count { it.status == "done" }, listed.project.children.size, inDay, listed.project.item.priority)
    }
    // A stable sort: rows that did not move keep the order of the Projects view.
    return rows.sortedBy { it.sinceSeconds ?: Long.MAX_VALUE }
}

private fun waiting(listed: ListedProject): Int =
    (listOf(listed.project.item) + listed.project.children).flatMap { item -> item.pullRequests.map { it.repo to it.number } }.toSet().size

/** The longest total of the rows, which every bar is drawn against so that lengths compare; at least 1, so that an empty bar has a scale. */
internal fun scaleOf(rows: List<ProgressRow>): Int = maxOf(1, rows.maxOfOrNull { it.total } ?: 1)

/** Whether a row is in what was picked: it has items in the picked window, or it stalled. Everything is in when nothing is picked. */
internal fun isInPicked(row: ProgressRow, picked: Picked?): Boolean = when (picked) {
    null -> true
    Picked.Stalled -> row.isStalled
    is Picked.Window -> (row.counts?.get(picked.index) ?: 0) > 0
}

/** What a picked window holds over the rows that were read: its items and the projects that have any. A row whose team was not read adds nothing. */
internal fun windowSum(rows: List<ProgressRow>, index: Int): Pair<Int, Int> {
    val inWindow = rows.mapNotNull { it.counts?.get(index) }
    return inWindow.sum() to inWindow.count { it > 0 }
}

/** The windows as spans of hours before the answer, the most recent first: 0 to 1, 1 to 3, ... from the ends the node gave. */
internal fun spansOf(windowHours: List<Int>): List<Pair<Int, Int>> =
    windowHours.mapIndexed { index, end -> (if (index == 0) 0 else windowHours[index - 1]) to end }
