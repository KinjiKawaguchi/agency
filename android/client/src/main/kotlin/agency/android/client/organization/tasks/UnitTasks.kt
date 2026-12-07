package agency.android.client.organization.tasks

import agency.android.client.node.Failure

/** Owner-only tickets of one org, read only from the admitted home node. */
fun interface UnitTasks { fun read(org: String): TasksRead }
sealed interface TasksRead {
    data class Ready(val answer: OrgTasks) : TasksRead
    data object Denied : TasksRead
    data class Failed(val reason: Failure) : TasksRead
}
data class OrgTasks(val org: String, val teams: List<TeamTasks>, val unavailable: Set<String>)
data class TeamTasks(val team: String, val projects: List<TaskProject>, val withoutProject: List<TaskItem>)
data class TaskProject(val item: TaskItem, val children: List<TaskItem>)
data class TaskItem(val ref: String, val title: String, val status: String, val priority: String?,
    val assignee: String?, val pullRequests: List<TaskPull>)
data class TaskPull(val repo: String, val number: Long, val title: String)
