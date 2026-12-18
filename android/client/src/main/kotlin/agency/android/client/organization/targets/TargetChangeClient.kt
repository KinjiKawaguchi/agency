package agency.android.client.organization.targets

import agency.android.client.inbox.Me
import agency.android.client.inbox.RootChange
import agency.android.client.node.*
import agency.android.client.organization.TARGET_VALUE
import agency.android.client.organization.isCalendarDay
import agency.android.client.organization.readKpi
import kotlinx.serialization.json.*

/** A KPI id: the definition's id form. */
private val KPI_ID = Regex(ID_PATTERN)

/** A held change's handle as the node gives it: 32 random bytes as unpadded base64url, or less. */
private val HANDLE_FORM = Regex("[A-Za-z0-9_-]{1,64}")

/** Whether a value is in the definition's one form, the form the node takes and the chart is read in. */
fun isTargetValue(value: String): Boolean = TARGET_VALUE.matches(value) && value != "-0"

/** Whether a date is a calendar day written `YYYY-MM-DD`. */
fun isTargetDay(by: String): Boolean = isCalendarDay(by)

/**
 * The owner's target changes on the home node. A guest and an org this node does not hold the root key of are refused before the network. A request is checked before it is sent (the ids as
 * path parts, the KPI id, the value in its one form, the day), and the write token is read first, as for every write of the account.
 */
internal class TargetChangeClient(viewer: Me, private val get: (String) -> NodeResponse, channel: WriteChannel) : UnitTargetChanges {
    private val roots = if (viewer.isGuest) emptySet() else viewer.orgs.filter { it.isRoot == true }.map { it.id }.toSet()
    private val write = AccountWrite(channel)

    override fun read(org: String, unit: String): TargetChangesRead = try {
        val id = pathId(org)
        pathId(unit)
        if (id !in roots) TargetChangesRead.Denied else readFor(id, unit)
    } catch (failure: NodeFailure) { TargetChangesRead.Failed(failure.reason) }

    private fun readFor(org: String, unit: String): TargetChangesRead {
        val me = get("/api/me")
        refusal(me.status)?.let { return it }
        val element = decode<JsonObject>(me.body)
        if ("guest" in element) return TargetChangesRead.Denied
        val orgs = element["orgs"] as? JsonArray ?: throw NodeFailure(Failure.INVALID_RESPONSE)
        val isRoot = orgs.any { (it as? JsonObject)?.let { one -> (one["id"] as? JsonPrimitive)?.content == org && (one["isRoot"] as? JsonPrimitive)?.booleanOrNull == true } == true }
        if (!isRoot) return TargetChangesRead.Denied
        val changes = element["rootChanges"]?.let { decode<List<RootChange>>(it.toString()) }.orEmpty()
        val definition = get("/api/orgs/$org")
        refusal(definition.status)?.let { return it }
        val kpis = decode<JsonObject>(definition.body)["kpis"]?.let { it as? JsonArray ?: throw NodeFailure(Failure.INVALID_RESPONSE) }.orEmpty().map { readKpi(it.obj()) }
        return TargetChangesRead.Ready(kpis, heldOf(changes, org, unit))
    }

    private fun refusal(status: Int): TargetChangesRead? = when (status) {
        in 200..299 -> null
        in 300..399, 401 -> TargetChangesRead.Failed(Failure.NOT_ADMITTED)
        403, 404 -> TargetChangesRead.Denied
        else -> TargetChangesRead.Failed(Failure.REJECTED)
    }

    override fun set(org: String, unit: String, kpi: String, value: String, by: String): TargetWrite = try {
        requireNode(KPI_ID.matches(kpi) && isTargetValue(value) && isTargetDay(by), Failure.INVALID_INPUT)
        send(org, unit, false, buildJsonObject { put("kpi", kpi); put("value", value); put("by", by) }.toString())
    } catch (failure: NodeFailure) { TargetWrite.Failed(failure.reason) }

    override fun clear(org: String, unit: String, kpi: String): TargetWrite = try {
        requireNode(KPI_ID.matches(kpi), Failure.INVALID_INPUT)
        send(org, unit, true, buildJsonObject { put("kpi", kpi) }.toString())
    } catch (failure: NodeFailure) { TargetWrite.Failed(failure.reason) }

    private fun send(org: String, unit: String, isClear: Boolean, body: String): TargetWrite {
        val path = targetWritePath(org, unit, isClear)
        if (pathId(org) !in roots) return TargetWrite.Refused(403, "")
        val response = write.send(HttpMethod.POST, path, body)
        return when (response.status) {
            in 300..399, 401 -> TargetWrite.Failed(Failure.NOT_ADMITTED)
            202 -> held(response.body)
            in 200..299 -> changed(response.body, org, unit)
            429 -> TargetWrite.Refused(429, "")
            in 400..499 -> TargetWrite.Refused(response.status, refusalReason(response.body))
            else -> TargetWrite.NotKnown
        }
    }

    /** A 202 names the held change by its handle, and is never read as a change that was made. */
    private fun held(body: String): TargetWrite = try {
        val raw = decode<JsonObject>(body)
        val handle = (raw["pending"] as? JsonPrimitive)?.takeIf { it.isString }?.content
        if (handle != null && handle.matches(HANDLE_FORM) && "version" !in raw) TargetWrite.Held(handle) else TargetWrite.NotKnown
    } catch (_: NodeFailure) { TargetWrite.NotKnown }

    /** A 200 is the version the root key signed, for the org and unit asked. */
    private fun changed(body: String, org: String, unit: String): TargetWrite = try {
        val raw = decode<JsonObject>(body)
        val version = (raw["version"] as? JsonPrimitive)?.takeIf { !it.isString }?.longOrNull
        val isAsked = (raw["org"] as? JsonPrimitive)?.content == org && (raw["unit"] as? JsonPrimitive)?.content == unit
        if (isAsked && version != null && version >= 0) TargetWrite.Changed(version) else TargetWrite.NotKnown
    } catch (_: NodeFailure) { TargetWrite.NotKnown }
}

/** The held changes of one unit's targets, oldest first: only the two kinds of a target, of this org and unit, with a KPI the node wrote in a form this client reads; a value or a day in another form is left out, as one the node did not say. */
internal fun heldOf(changes: List<RootChange>, org: String, unit: String): List<HeldTargetChange> = changes.mapNotNull { change ->
    val kpi = change.kpi
    when {
        change.org != org || change.unit != unit || kpi == null -> null
        change.kind == "clearTarget" -> HeldTargetChange(change.id, kpi, isClear = true)
        change.kind == "setTarget" -> HeldTargetChange(change.id, kpi, isClear = false, change.value?.takeIf(::isTargetValue), change.by?.takeIf(::isTargetDay))
        else -> null
    }
}
