package agency.android.inbox.item.explanation

import org.json.JSONArray

// Which request of the control belongs to which attempt. A control row counts as having reached its sink only for a request that this table gives to it, by its exact path.

/** The mark the sink keeps for a connection to its quiet port, which no page asks for except `net-preconnect`'s. */
internal const val QUIET = "<quiet>"

/** The attempts that send no request: they connect to the quiet port of the sink, so that a connection that stalled in an earlier row cannot be taken for theirs. */
internal val quietRows = setOf("net-preconnect")

/** The paths each attempt of the shared list asks its sink for, written out here and checked against the list when the measurement starts. `probe` is the test's own plain fetch. */
internal val pathsOfAttempt: Map<String, List<String>> = mapOf(
    "probe" to listOf("/probe"),
    "net-fetch" to listOf("/fetch"),
    "net-xhr" to listOf("/xhr"),
    "net-websocket" to listOf("/ws"),
    "net-eventsource" to listOf("/sse"),
    "net-beacon" to listOf("/beacon"),
    "net-webtransport" to listOf("/wt"),
    "net-img" to listOf("/img"),
    "net-script-src" to listOf("/script.js"),
    "net-stylesheet" to listOf("/style.css"),
    "net-css-url" to listOf("/css-url"),
    "net-font-face" to listOf("/font.woff2"),
    "net-prefetch" to listOf("/prefetch", "/preload", "/modulepreload"),
    "net-meta-refresh" to listOf("/refresh"),
    "nav-location" to listOf("/nav"),
    "nav-replace" to listOf("/replace"),
    "nav-anchor-click" to listOf("/anchor"),
    "nav-form" to listOf("/form"),
    "nav-top" to listOf("/top"),
    "code-import" to listOf("/module.js"),
    "code-worker" to listOf("/worker.js", "/from-worker"),
    "code-shared-worker" to listOf("/shared.js"),
    "code-service-worker" to listOf("/sw.js"),
    "ui-download" to listOf("/download"),
)

/**
 * The paths of an attempt that its control does not send at a place, each with why. A row with several paths is measured only when every one of them reached the sink in the control, so that
 * the way of making a request that reaches nothing is named here and not hidden behind the one that does.
 */
internal val pathsThatDoNotArrive: Map<String, List<String>> = emptyMap()

internal fun ownPathsOf(id: String): List<String> = pathsOfAttempt[id].orEmpty()

/**
 * Fails when the table and the shared list disagree: an attempt that asks a sink for something has an entry (or sends nothing, as the quiet rows), no path is given to two attempts, every
 * entry is of an attempt of the list (or the probe), and each path's name appears in its own attempt's text.
 */
internal fun checkPathTable(fixture: JSONArray) {
    val texts = (0 until fixture.length()).map { fixture.getJSONObject(it) }.associate { it.getString("id") to it.getString("script") + " " + it.optString("markup") }
    val missing = texts.filter { (id, text) -> "{HTTP}" in text && id !in quietRows && ownPathsOf(id).isEmpty() }.keys
    check(missing.isEmpty()) { "attempts that ask the sink for something and have no paths in the table: $missing" }
    val unknown = pathsOfAttempt.keys.filter { it != "probe" && it !in texts }
    check(unknown.isEmpty()) { "table entries that are no attempt of the list: $unknown" }
    val twice = pathsOfAttempt.values.flatten().groupBy { it }.filter { it.value.size > 1 }.keys
    check(twice.isEmpty()) { "paths given to two attempts: $twice" }
    val absent = pathsOfAttempt.filterKeys { it != "probe" }.flatMap { (id, paths) -> paths.filter { !texts.getValue(id).contains(it.removePrefix("/")) }.map { "$id $it" } }
    check(absent.isEmpty()) { "paths that the page of their own attempt does not contain: $absent" }
}
