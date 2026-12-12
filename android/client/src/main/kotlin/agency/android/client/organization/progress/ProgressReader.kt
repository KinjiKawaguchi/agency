package agency.android.client.organization.progress

import agency.android.client.node.*
import agency.android.client.organization.state.*
import agency.android.client.text.hasHidden
import kotlinx.serialization.json.*

/** The most items a window can hold: ten reads of 500 events, the node's cut (`cut`). */
private const val MOST_IN_A_WINDOW = 5000L
/** A window ends at most a week back. */
private const val LONGEST_WINDOW_HOURS = 24L * 7
private const val LONGEST_REFERENCE = 200

/** Checked whole before a screen draws any of it, as the web's `readProjectsProgress`: a count the node did not give is never drawn. */
internal fun readProjectsProgress(body: String, org: String): ProjectsProgress {
    val raw = decode<JsonObject>(body)
    requireNode(raw.string("org") == org)
    val generatedAt = raw.string("generatedAt")
    requireNode(wireInstant(generatedAt) != null)
    val windows = raw.array("windowHours").map { whole(it, LONGEST_WINDOW_HOURS).toInt() }
    requireNode(windows.isNotEmpty() && windows.first() > 0 && windows.zipWithNext().all { (earlier, later) -> earlier < later })
    val projects = raw.array("projects").map { project(it.objectValue(), windows.size) }
    requireNode(projects.map { it.team to it.project }.distinct().size == projects.size)
    val unavailable = raw.array("unavailable").map { one ->
        val team = one.objectValue()
        requireNode(team.string("reason").isNotEmpty())
        nodeId(team.string("team"))
    }
    val cut = if ("cut" in raw) raw.array("cut").map { nodeId(it.text()) } else emptyList()
    return ProjectsProgress(org, generatedAt, windows, projects, unavailable, cut)
}

private fun project(raw: JsonObject, windows: Int): ProjectProgress {
    val counts = raw.array("counts").map { whole(it, MOST_IN_A_WINDOW).toInt() }
    // A project is listed because it moved: one count for each window, and at least one item.
    requireNode(counts.size == windows && counts.any { it > 0 })
    val lastAt = raw.string("lastAt")
    requireNode(wireInstant(lastAt) != null)
    // A node of an older release gives none, and the answer is read without it; one that is given is checked as any count here.
    val doneIn24Hours = raw["doneIn24Hours"]?.let { whole(it, MOST_IN_A_WINDOW).toInt() }
    return ProjectProgress(nodeId(raw.string("team")), reference(raw.string("project")), counts, lastAt, doneIn24Hours, doneCounts(raw, windows, doneIn24Hours))
}

/** The tasks done in each window: one count for each window and, when the node also gave their sum for the day, the same sum; none when the node gave none. */
private fun doneCounts(raw: JsonObject, windows: Int, inDay: Int?): List<Int>? {
    val counts = raw["doneCounts"]?.let { given -> (given as? JsonArray ?: throw NodeFailure(Failure.INVALID_RESPONSE)).map { whole(it, MOST_IN_A_WINDOW).toInt() } } ?: return null
    requireNode(counts.size == windows && (inDay == null || counts.sum() == inDay))
    return counts
}

/** The epic's reference joins the project with the tickets, so it is kept as the node wrote it, or refused. */
private fun reference(value: String): String {
    requireNode(value.isNotEmpty() && value.codePointCount(0, value.length) <= LONGEST_REFERENCE && !hasHidden(value))
    return value
}

private fun JsonElement.text(): String {
    val value = this as? JsonPrimitive ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    requireNode(value.isString)
    return value.content
}

private fun whole(value: JsonElement, most: Long): Long {
    val raw = value as? JsonPrimitive ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    requireNode(!raw.isString)
    val number = try { raw.content.toBigDecimal().longValueExact() }
        catch (_: NumberFormatException) { throw NodeFailure(Failure.INVALID_RESPONSE) }
        catch (_: ArithmeticException) { throw NodeFailure(Failure.INVALID_RESPONSE) }
    requireNode(number in 0..most)
    return number
}
