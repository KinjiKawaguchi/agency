package agency.android.client.organization.outcomes

import agency.android.client.node.Failure
import agency.android.client.organization.KpiUnit

/**
 * The numbers the org's KPIs have (docs/protocol.md, "Outcomes"), read only from the admitted home node and only by the owner:
 * the numbers are business data that stay on the owner's node. Nothing here works out a movement or fills a day with no number.
 */
fun interface OutcomesReads {
    /** `GET /api/orgs/<org>/outcomes?days=<days>` for 1 to 90 days. No capability is asked for: the node answers 403 to anyone but the owner. */
    fun org(org: String, days: Int): OutcomesRead
}

sealed interface OutcomesRead {
    data class Ready(val outcomes: Outcomes) : OutcomesRead
    /** Nothing to show: a guest, an org of no account, or a node that answered 403 or 404 (not the owner's numbers), which is not asked again. */
    data object Denied : OutcomesRead
    data class Failed(val reason: Failure) : OutcomesRead
}

/** The last [days] calendar days up to [until], the node's today; a series for each KPI of the definition, in its order. */
data class Outcomes(val org: String, val days: Int, val from: String, val until: String, val generatedAt: String,
    val series: List<KpiSeries>)

/** [points] are the days that have a number, oldest first: a day with none is a gap, never 0. [before] is the baseline a movement is read from. */
data class KpiSeries(val kpi: OutcomeKpi, val points: List<NumberOnDay>, val before: NumberOnDay?, val unread: Boolean = false,
    val uncounted: Uncounted? = null)

/** Why the plugin a KPI takes its numbers from has none to give when no read failed; [word] is the node's. */
enum class Uncounted(val word: String) {
    NOTHING_TO_COUNT("nothingToCount"), COUNTED_ELSEWHERE("countedElsewhere"),
    NO_TEAM_OR_REPOSITORY("noTeamOrRepository"), SHARED_REPOSITORY("sharedRepository"),
}

/** [goodWhen] is absent when the node said nothing or something this app does not know: the movement is then not called better or worse. */
data class OutcomeKpi(val id: String, val label: String, val unit: KpiUnit, val currency: String?, val goodWhen: GoodWhen?)
enum class GoodWhen { HIGHER, LOWER }

data class NumberOnDay(val date: String, val value: Double, val note: String?)
