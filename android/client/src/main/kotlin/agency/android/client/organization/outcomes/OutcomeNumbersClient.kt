package agency.android.client.organization.outcomes

import agency.android.client.inbox.Me
import agency.android.client.node.*
import kotlinx.serialization.json.*

/**
 * The owner's numbers of the org's KPIs: a guest and an org of no account are refused before the network; the org and the KPI are checked as ids; the write token is read first (nothing is
 * sent if that fails) and is asked again once for the node's refusal of a stale one, and for no other 403. An entry is not repeatable (a second one for the day is another entry), so a write
 * whose answer did not come, or is not the entry asked, is [NumberWrite.NotKnown]: never a failure, never done, and never sent again here.
 */
internal class OutcomeNumbersClient(viewer: Me, channel: WriteChannel, private val get: (String) -> NodeResponse) : OutcomeNumbers {
    private val allowed = !viewer.isGuest
    private val orgs = viewer.orgs.map { it.id }.toSet()
    private val write = AccountWrite(channel)

    override fun history(org: String, kpi: String): NumberHistoryRead = try {
        val id = pathId(org)
        val kpiId = pathId(kpi)
        if (!allowed || id !in orgs) NumberHistoryRead.Denied else listed(get("${observationPath(id)}?kpi=$kpiId&limit=$HISTORY_LIMIT"), kpiId)
    } catch (failure: NodeFailure) { NumberHistoryRead.Failed(failure.reason) }

    private fun listed(response: NodeResponse, kpi: String): NumberHistoryRead = when (response.status) {
        403, 404 -> NumberHistoryRead.Denied
        in 300..399, 401 -> NumberHistoryRead.Failed(Failure.NOT_ADMITTED)
        in 200..299 -> readNumberHistory(response.body).let { entries ->
            requireNode(entries.all { it.kpi == kpi })
            NumberHistoryRead.Ready(entries)
        }
        else -> NumberHistoryRead.Failed(Failure.REJECTED)
    }

    override fun enter(org: String, input: NumberInput): NumberWrite = try {
        val path = observationPath(org)
        requireNode(isObservationPath(path), Failure.INVALID_INPUT)
        requireNode(pathId(input.kpi) == input.kpi && input.value.abs() <= MOST_VALUE, Failure.INVALID_INPUT)
        if (!allowed || pathId(org) !in orgs) NumberWrite.Refused(403, "") else sent(write.send(HttpMethod.POST, path, observationBody(input)), input)
    } catch (failure: NodeFailure) { NumberWrite.Failed(failure.reason) }

    private fun sent(response: NodeResponse, input: NumberInput): NumberWrite = when (response.status) {
        in 300..399, 401 -> NumberWrite.Failed(Failure.NOT_ADMITTED)
        in 200..299 -> try { done(response.body, input) } catch (_: NodeFailure) { NumberWrite.NotKnown }
        429 -> NumberWrite.Refused(429, "")
        in 400..499 -> NumberWrite.Refused(response.status, refusalReason(response.body))
        else -> NumberWrite.NotKnown
    }

    /** The answer is the entry asked for: the same KPI, the same day and the same number. Any other is not shown as done. */
    private fun done(body: String, input: NumberInput): NumberWrite {
        val entry = readNumberEntry(decode<JsonObject>(body))
        val isAsked = entry.kpi == input.kpi && entry.date == input.date.toString() && entry.value == input.value.toDouble()
        return if (isAsked) NumberWrite.Done(entry) else NumberWrite.NotKnown
    }
}

/** The body of a write: the KPI, the day and the number as the decimal written (never `1.0E7`), and no other member: the node sets who entered it and when. */
internal fun observationBody(input: NumberInput): String =
    """{"kpi":${JsonPrimitive(input.kpi)},"date":"${input.date}","value":${input.value.stripTrailingZeros().toPlainString()}}"""
