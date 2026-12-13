package agency.android.client.organization.state

import agency.android.client.node.*
import agency.android.client.text.shownLabel
import kotlinx.serialization.json.*

internal fun readActivity(body: String, org: String, team: String, since: String): ActivityPage {
    val raw = decode<JsonObject>(body)
    requireNode(raw.string("org") == org && raw.string("team") == team)
    val generated = raw.string("generatedAt")
    requireNode(wireInstant(generated) != null)
    val events = raw.array("events").map { it.objectValue() }
    val ids = events.map { it.string("id") }
    requireNode(events.size <= 1000 && ids.distinct().size == ids.size)
    requireNode(ids.all { Regex("[a-z0-9-]{1,64}").matches(it) })
    val times = events.map { wireInstant(it.string("at")) ?: throw NodeFailure(Failure.INVALID_RESPONSE) }
    val start = wireInstant(since) ?: throw NodeFailure(Failure.INVALID_INPUT)
    requireNode(times.all { it > start } && times.zipWithNext().all { (a, b) -> a <= b })
    val truncated = raw.bool("truncated")
    requireNode(!truncated || events.isNotEmpty())
    return ActivityPage(generated, events.mapNotNull(::event), truncated, events.lastOrNull()?.string("at") ?: generated)
}

private fun event(raw: JsonObject): UnitEvent? {
    val id = raw.string("id")
    val at = raw.string("at")
    val kind = raw.string("kind")
    return when (kind) {
        "message" -> UnitEvent.Message(id, at, raw.label("from"), raw.label("to"), raw.label("summary", 120))
        "itemAdded", "statusChanged", "prOpened", "prMerged" -> UnitEvent.Item(id, at, kind,
            raw.label("ref"), raw.label("title"), raw.optionalString("assignee")?.let(::shownLabel),
            if (kind == "statusChanged") raw.workStatus("from") else null,
            if (kind == "statusChanged") raw.workStatus("to") else null,
            if (kind == "prOpened" || kind == "prMerged") raw.optionalString("by")?.let(::shownLabel) else null)
        else -> null // A newer runtime's unknown kind does not erase the known events.
    }
}

private fun JsonObject.label(key: String, limit: Int = 200): String {
    val value = string(key)
    requireNode(value.codePointCount(0, value.length) <= limit)
    return shownLabel(value)
}
private fun JsonObject.workStatus(key: String): String = string(key).also {
    requireNode(it in setOf("backlog", "next", "inProgress", "release", "done"))
}
