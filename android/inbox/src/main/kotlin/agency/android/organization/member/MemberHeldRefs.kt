package agency.android.organization.member

import agency.android.client.organization.tasks.TaskItem
import agency.android.client.organization.tasks.TeamTasks
import agency.android.client.organization.tasks.TasksRead
import agency.android.client.reading.Reading
import agency.android.organization.tasks.TasksReading

/**
 * The refs of the tasks and projects a member holds, in any state (the backlog and the done ones too), and whether the tickets are still asked. The tickets are the owner's alone: where
 * the node does not give them to the viewer, or they could not be read, there are no refs and nothing is waited for (`heldRefs.ts` and `useHeldRefs` of the web).
 */
internal data class HeldRefs(val refs: Set<String>, val isAwaited: Boolean)

/** A task or project is the member's when its assignee is exactly the name the team of its board gives them (`names`, by team): the same name in another team's board is another member. */
internal fun heldRefsOf(tasks: TasksReading, names: Map<String, String>): HeldRefs {
    if (tasks == Reading.Loading) return HeldRefs(emptySet(), isAwaited = true)
    val ready = (tasks as? Reading.Complete)?.value as? TasksRead.Ready ?: return HeldRefs(emptySet(), isAwaited = false)
    val refs = ready.answer.teams.flatMap { board -> names[board.team]?.let { refsHeldBy(board, it) }.orEmpty() }.toSet()
    return HeldRefs(refs, isAwaited = false)
}

private fun refsHeldBy(board: TeamTasks, name: String): List<String> {
    val items: List<TaskItem> = board.projects.flatMap { listOf(it.item) + it.children } + board.withoutProject
    return items.filter { it.assignee == name }.map { it.ref }
}
