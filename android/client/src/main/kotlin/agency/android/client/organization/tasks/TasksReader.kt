package agency.android.client.organization.tasks

import agency.android.client.node.*
import agency.android.client.text.shownLabel
import kotlinx.serialization.json.*

private val statuses = setOf("backlog", "next", "inProgress", "release", "done")
private val priorities = setOf("highest", "high", "medium", "low", "deferred")

/** Wire identity is checked before any data reaches grouping or a count. Unknown enum words survive. */
internal fun readTasks(body: String, org: String): OrgTasks {
    val raw = decode<JsonObject>(body)
    requireNode(raw.text("org") == org)
    raw.text("generatedAt")
    val teams = raw.list("teams").map { readTeam(it.obj(), org) }
    val unavailable = raw.list("unavailable").map {
        val one = it.obj()
        one.text("reason")
        one.text("team")
    }
    val all = teams.map { it.team } + unavailable
    requireNode(all.distinct().size == all.size)
    return OrgTasks(org, teams, unavailable.toSet())
}

private fun readTeam(raw: JsonObject, org: String): TeamTasks {
    requireNode(raw.text("org") == org)
    raw.text("generatedAt")
    val team = raw.text("team")
    val epics = raw.list("epics")
    requireNode(epics.size <= 500)
    val projects = epics.map { value ->
        val epic = value.obj()
        TaskProject(readItem(epic), epic.list("children").map { readItem(it.obj()) })
    }
    val without = raw.list("withoutEpic").map { readItem(it.obj()) }
    val all = projects.flatMap { listOf(it.item) + it.children } + without
    requireNode(all.size <= 5000 && all.map { it.ref }.distinct().size == all.size)
    return TeamTasks(team, projects, without)
}

private fun readItem(raw: JsonObject): TaskItem {
    val ref = raw.text("ref")
    requireNode(ref.codePointCount(0, ref.length) <= 200 && shownLabel(ref) == ref)
    val title = raw.label("title")
    val status = (raw["status"] as? JsonPrimitive)?.takeIf { it.isString }?.content
        ?.takeIf { it in statuses } ?: "unknown"
    val priority = if ("effectivePriority" !in raw) null else
        (raw["effectivePriority"] as? JsonPrimitive)?.takeIf { it.isString }?.content?.takeIf { it in priorities } ?: "unknown"
    val assignee = if ("assignee" in raw) raw.label("assignee", nonempty = true) else null
    if ("team" in raw) raw.label("team", nonempty = true)
    if ("points" in raw) raw.count("points")
    val pulls = raw.list("pullRequests")
    requireNode(pulls.size <= 50)
    val read = pulls.map { readPull(it.obj()) }
    requireNode(read.map { it.repo to it.number }.distinct().size == read.size)
    return TaskItem(ref, title, status, priority, assignee, read)
}

private fun readPull(raw: JsonObject): TaskPull {
    val repo = raw.text("repo")
    requireNode(Regex("[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+").matches(repo))
    val number = raw.count("number")
    requireNode(number > 0)
    return TaskPull(repo, number, raw.label("title"))
}
private fun JsonElement.obj() = this as? JsonObject ?: throw NodeFailure(Failure.INVALID_RESPONSE)
private fun JsonObject.list(key: String) = this[key] as? JsonArray ?: throw NodeFailure(Failure.INVALID_RESPONSE)
private fun JsonObject.text(key: String, nonempty: Boolean = true): String {
    val raw = this[key] as? JsonPrimitive ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    requireNode(raw.isString && (!nonempty || raw.content.isNotEmpty()))
    return raw.content
}
private fun JsonObject.label(key: String, nonempty: Boolean = false): String {
    val raw = text(key, nonempty)
    requireNode(raw.codePointCount(0, raw.length) <= 200)
    return shownLabel(raw)
}
private fun JsonObject.count(key: String): Long {
    val raw = this[key] as? JsonPrimitive ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    requireNode(!raw.isString)
    val value = raw.longOrNull ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    requireNode(value in 0..9_007_199_254_740_991L)
    return value
}
