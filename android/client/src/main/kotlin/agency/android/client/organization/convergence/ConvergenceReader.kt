package agency.android.client.organization.convergence

import agency.android.client.inbox.ReasonCode
import agency.android.client.node.*
import agency.android.client.organization.state.*
import agency.android.client.text.peerText
import agency.android.client.text.shownLabel
import kotlinx.serialization.json.*

/** The largest whole number a version can be: the web reads a JSON number as a safe integer, and so does this. */
private const val LARGEST_VERSION = 9_007_199_254_740_991L

/**
 * Checked whole before a screen draws any of it, as the web's `readConvergence`: a version the node did not give is never drawn. A team state
 * this app does not know (a newer node's) is read as unknown and not drawn; a reason code it does not know is read as unknown and the node's
 * sentence is drawn as one line of a peer's text; a node's label, origin and release are made printable.
 */
internal fun readConvergence(body: String, org: String): OrgConvergence {
    val raw = decode<JsonObject>(body)
    requireNode(raw.string("org") == org)
    val newest = raw["newest"].objectValue()
    val since = newest.optionalTime("since")
    return OrgConvergence(org, NewestVersion(version(newest["version"]), since), raw.array("nodes").map { node(it.objectValue()) })
}

private fun node(raw: JsonObject): ConvergenceNode {
    val about = raw["node"].objectValue()
    val state = when (raw.string("state")) {
        "read" -> NodeConvergenceState.Read(version(raw["version"]), raw.optionalTime("tookAt"), raw.bool("isLate"), raw.array("teams").map { team(it.objectValue()) })
        "unreachable" -> {
            val reason = raw.string("reason")
            requireNode(reason.isNotEmpty())
            NodeConvergenceState.Unreachable(peerText(reason), ReasonCode.read(raw.string("code")) ?: throw NodeFailure(Failure.INVALID_RESPONSE))
        }
        "notOffered" -> NodeConvergenceState.NotOffered(shownLabel(nonEmpty(raw.string("release"))))
        else -> throw NodeFailure(Failure.INVALID_RESPONSE)
    }
    return ConvergenceNode(shownLabel(nonEmpty(about.string("origin"))), shownLabel(nonEmpty(about.string("label"))), raw.bool("isHome"), state)
}

private fun team(raw: JsonObject): TeamConvergence {
    val team = raw.string("team")
    requireNode(team.matches(ID_FORM))
    val state = when (raw.string("state")) {
        "running" -> TeamState.Running(raw["applied"]?.let { version(it) })
        "notStarted" -> TeamState.NotStarted
        "notConfigured" -> TeamState.NotConfigured
        else -> TeamState.Unknown
    }
    return TeamConvergence(team, state)
}

private fun nonEmpty(value: String): String { requireNode(value.isNotEmpty()); return value }

private fun JsonObject.optionalTime(key: String): String? = if (key in this) nonEmpty(string(key)) else null

private fun version(value: JsonElement?): Long {
    val raw = value as? JsonPrimitive ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    requireNode(!raw.isString)
    val number = try { raw.content.toBigDecimal().longValueExact() }
        catch (_: NumberFormatException) { throw NodeFailure(Failure.INVALID_RESPONSE) }
        catch (_: ArithmeticException) { throw NodeFailure(Failure.INVALID_RESPONSE) }
    requireNode(number in 0..LARGEST_VERSION)
    return number
}
