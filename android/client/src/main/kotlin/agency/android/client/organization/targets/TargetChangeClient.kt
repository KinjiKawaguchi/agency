package agency.android.client.organization.targets

import agency.android.client.organization.changes.OrgChangeWrite
import agency.android.client.inbox.Me
import agency.android.client.inbox.RootChange
import agency.android.client.node.*
import agency.android.client.organization.TARGET_VALUE
import agency.android.client.organization.isCalendarDay
import agency.android.client.organization.readKpi
import agency.android.client.organization.changes.HeldChanges
import agency.android.client.organization.changes.OrgChangeDesk
import agency.android.client.organization.changes.heldRefusal
import agency.android.client.organization.changes.says
import kotlinx.serialization.json.*

/** A KPI id: the definition's id form. */
private val KPI_ID = Regex(ID_PATTERN)

/** Whether a value is in the definition's one form, the form the node takes and the chart is read in. */
fun isTargetValue(value: String): Boolean = TARGET_VALUE.matches(value) && value != "-0"

/** Whether a date is a calendar day written `YYYY-MM-DD`. */
fun isTargetDay(by: String): Boolean = isCalendarDay(by)

/**
 * The owner's target changes on the home node. A request is checked before it is sent (the ids as path parts, the KPI id, the value in its one form, the day); who may ask, and what an
 * answer comes to, are [OrgChangeDesk]'s.
 */
internal class TargetChangeClient(viewer: Me, private val get: (String) -> NodeResponse, channel: WriteChannel) : UnitTargetChanges {
    private val desk = OrgChangeDesk(viewer, get, channel)

    override fun read(org: String, unit: String): TargetChangesRead = try {
        val id = pathId(org)
        pathId(unit)
        if (!desk.isRoot(id)) TargetChangesRead.Denied else readFor(id, unit)
    } catch (failure: NodeFailure) { TargetChangesRead.Failed(failure.reason) }

    private fun readFor(org: String, unit: String): TargetChangesRead {
        val changes = when (val held = desk.held(org)) {
            is HeldChanges.Ready -> held.changes
            else -> return refusedRead(held)
        }
        val definition = get("/api/orgs/$org")
        heldRefusal(definition.status)?.let { return refusedRead(it) }
        val kpis = decode<JsonObject>(definition.body)["kpis"]?.let { it as? JsonArray ?: throw NodeFailure(Failure.INVALID_RESPONSE) }.orEmpty().map { readKpi(it.obj()) }
        return TargetChangesRead.Ready(kpis, heldOf(changes, org, unit))
    }

    private fun refusedRead(refusal: HeldChanges): TargetChangesRead =
        if (refusal is HeldChanges.Failed) TargetChangesRead.Failed(refusal.reason) else TargetChangesRead.Denied

    override fun set(org: String, unit: String, kpi: String, value: String, by: String): OrgChangeWrite = try {
        requireNode(KPI_ID.matches(kpi) && isTargetValue(value) && isTargetDay(by), Failure.INVALID_INPUT)
        send(org, unit, false, buildJsonObject { put("kpi", kpi); put("value", value); put("by", by) }.toString())
    } catch (failure: NodeFailure) { OrgChangeWrite.Failed(failure.reason) }

    override fun clear(org: String, unit: String, kpi: String): OrgChangeWrite = try {
        requireNode(KPI_ID.matches(kpi), Failure.INVALID_INPUT)
        send(org, unit, true, buildJsonObject { put("kpi", kpi) }.toString())
    } catch (failure: NodeFailure) { OrgChangeWrite.Failed(failure.reason) }

    /** A 200 is the version the root key signed, for the org and unit asked. */
    private fun send(org: String, unit: String, isClear: Boolean, body: String): OrgChangeWrite =
        desk.send(pathId(org), targetWritePath(org, unit, isClear), body) { it.says("org", org) && it.says("unit", unit) }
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
