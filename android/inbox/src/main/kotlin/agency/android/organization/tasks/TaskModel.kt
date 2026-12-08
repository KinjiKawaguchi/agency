package agency.android.organization.tasks

import agency.android.client.organization.OrganizationChart
import agency.android.client.organization.tasks.*

internal data class TaskKey(val team: String, val ref: String)
internal data class ListedTask(val team: String, val item: TaskItem, val project: TaskKey? = null, val projectTitle: String? = null)
internal data class ListedProject(val team: String, val project: TaskProject)
internal data class MissingTasks(val team: String, val named: Boolean)
internal data class ScopedTasks(val hasTeams: Boolean, val teamIds: List<String>, val tasks: List<ListedTask>,
    val projects: List<ListedProject>, val missing: List<MissingTasks>)
internal data class TaskFilters(val priority: String = "all", val assignee: String = "all",
    val project: TaskKey? = null, val noProject: Boolean = false)
internal val taskStates = listOf("inProgress", "release", "next", "backlog", "done", "unknown")
internal fun scopeTasks(chart: OrganizationChart, unit: String, answer: OrgTasks): ScopedTasks {
    val ids = agency.android.organization.teamsUnder(chart, unit).map { it.id }
    val teams = ids.mapNotNull { id -> answer.teams.find { it.team == id } }
    val missing = ids.filter { id -> teams.none { it.team == id } }.map { MissingTasks(it, it in answer.unavailable) }
    val projects = teams.flatMap { team -> team.projects.map { ListedProject(team.team, it.copy(item = it.item.copy(title = shortTitle(it.item.title)))) } }
    return ScopedTasks(ids.isNotEmpty(), ids, teams.flatMap(::listedTasksOf), projects, missing)
}
/** The tasks of one team's board, those of a project first in the order the node gave the projects, then those in no project. */
internal fun listedTasksOf(team: TeamTasks): List<ListedTask> = team.projects.flatMap { project ->
    project.children.map { ListedTask(team.team, it, TaskKey(team.team, project.item.ref), shortTitle(project.item.title)) }
} + team.withoutProject.map { ListedTask(team.team, it) }
private fun matches(item: TaskItem, f: TaskFilters): Boolean =
    (f.priority == "all" || (item.priority?.takeUnless { it == "unknown" } ?: "none") == f.priority) &&
        (f.assignee == "all" || (item.assignee ?: "none") == f.assignee)
internal fun filterTasks(tasks: List<ListedTask>, filter: TaskFilters): List<ListedTask> = tasks.filter {
    matches(it.item, filter) && (!filter.noProject || it.project == null) && (filter.project == null || it.project == filter.project)
}
internal fun taskGroups(tasks: List<ListedTask>): Map<String, List<ListedTask>> = taskStates.mapNotNull { state ->
    tasks.filter { it.item.status == state }.sortedByDescending { priorityLevel(it.item.priority) }
        .takeIf { it.isNotEmpty() }?.let { state to it }
}.toMap()
internal fun filterProjects(projects: List<ListedProject>, filter: TaskFilters): List<ListedProject> = projects.filter {
    matches(it.project.item, filter) && !filter.noProject && (filter.project == null || filter.project == TaskKey(it.team, it.project.item.ref))
}.sortedWith(compareBy<ListedProject> { taskStates.indexOf(it.project.item.status) }
    .thenByDescending { priorityLevel(it.project.item.priority) })
private fun priorityLevel(value: String?) = when (value) { "highest" -> 4; "high" -> 3; "medium" -> 2; "low" -> 1; "deferred" -> 0; else -> -1 }

/** Match the web's board prefixes without changing a task's authored title or wire identity. */
internal fun shortTitle(title: String): String {
    val space = "[\\t-\\r \\u00a0\\u1680\\u2000-\\u200a\\u2028\\u2029\\u202f\\u205f\\u3000\\ufeff]"
    return title.replace(Regex("^Epic:$space*", RegexOption.IGNORE_CASE), "")
        .replace(Regex("^[a-z]+(\\([^)]*\\))?!?:$space+"), "")
}
