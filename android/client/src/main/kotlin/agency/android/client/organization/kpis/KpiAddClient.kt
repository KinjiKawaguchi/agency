package agency.android.client.organization.kpis

import agency.android.client.inbox.Me
import agency.android.client.inbox.RootChange
import agency.android.client.node.*
import agency.android.client.organization.changes.HeldChanges
import agency.android.client.organization.changes.OrgChangeDesk
import agency.android.client.organization.changes.OrgChangeWrite
import agency.android.client.organization.changes.says
import java.security.MessageDigest
import kotlinx.serialization.json.*

/** The longest name a KPI can have, in characters; the node also refuses one that hides or reorders how it reads. */
const val KPI_LABEL_MAX = 80

/** Whether a name, as it is sent, has a length the node takes. */
fun isKpiLabel(label: String): Boolean = label.isNotBlank() && label.codePointCount(0, label.length) <= KPI_LABEL_MAX

/**
 * The id of a new KPI, which the owner is not asked for: made from what they say of it, so that the same KPI asked for twice is one change, and one that is already stated is refused
 * by the node instead of being stated twice.
 */
internal fun kpiIdOf(kpi: NewKpi): String {
    val said = "${kpi.unit.name}\n${kpi.isHigherBetter}\n${kpi.label}"
    val digest = MessageDigest.getInstance("SHA-256").digest(said.toByteArray(Charsets.UTF_8))
    return "kpi-" + digest.take(6).joinToString("") { "%02x".format(it) }
}

/** The body the node reads. The kind sorts the KPI and changes nothing a client shows: money is a business number, the others are the product's. */
internal fun kpiBody(kpi: NewKpi): JsonObject = buildJsonObject {
    put("id", kpiIdOf(kpi))
    put("label", kpi.label)
    put("kind", if (kpi.unit == NewKpiUnit.USD) "business" else "product")
    put("unit", when (kpi.unit) {
        NewKpiUnit.PERCENT -> "percent"
        NewKpiUnit.COUNT -> "count"
        NewKpiUnit.USD -> "money"
        NewKpiUnit.SECONDS -> "seconds"
    })
    if (kpi.unit == NewKpiUnit.USD) put("currency", "USD")
    put("goodWhen", if (kpi.isHigherBetter) "higher" else "lower")
}

/** The owner's new KPIs on the home node. Who may ask, and what an answer comes to, are [OrgChangeDesk]'s. */
internal class KpiAddClient(viewer: Me, get: (String) -> NodeResponse, channel: WriteChannel) : OrgKpiAdds {
    private val desk = OrgChangeDesk(viewer, get, channel)

    override fun held(org: String): HeldKpisRead = try {
        val id = pathId(org)
        if (!desk.isRoot(id)) HeldKpisRead.Denied else when (val held = desk.held(id)) {
            is HeldChanges.Ready -> HeldKpisRead.Ready(heldKpisOf(held.changes, id))
            HeldChanges.Denied -> HeldKpisRead.Denied
            is HeldChanges.Failed -> HeldKpisRead.Failed(held.reason)
        }
    } catch (failure: NodeFailure) { HeldKpisRead.Failed(failure.reason) }

    /** A 200 is the version the root key signed, for the org and KPI asked. */
    override fun add(org: String, kpi: NewKpi): OrgChangeWrite = try {
        requireNode(isKpiLabel(kpi.label), Failure.INVALID_INPUT)
        val id = pathId(org)
        desk.send(id, kpiWritePath(id), kpiBody(kpi).toString()) { it.says("org", id) && it.says("kpi", kpiIdOf(kpi)) }
    } catch (failure: NodeFailure) { OrgChangeWrite.Failed(failure.reason) }
}

/** The new KPIs of one org that wait, oldest first; one the node named in a form this client does not read is left out. */
internal fun heldKpisOf(changes: List<RootChange>, org: String): List<HeldKpi> = changes.mapNotNull { change ->
    change.newKpi?.takeIf { change.org == org && change.kind == "addKpi" }?.let { HeldKpi(change.id, it.label) }
}
