package agency.android.client.organization.outcomes

import agency.android.client.node.Failure

/** Definition metadata is separate from the owner's measured numbers. Unknown measured units stay plain numbers. */
data class KpiInfo(val id: String, val label: String, val kind: String, val unit: String,
    val goodWhen: String?, val currency: String? = null)
data class Target(val kpi: String, val value: String, val by: String)
data class Outcomes(val org: String, val days: Int, val from: String, val until: String, val series: List<KpiSeries>)
data class KpiSeries(val kpi: KpiInfo, val points: List<KpiPoint>, val before: KpiPoint? = null)
data class KpiPoint(val date: String, val value: Double)
interface OutcomeReads { fun read(org: String): OutcomesRead }
sealed interface OutcomesRead {
    data class Ready(val value: Outcomes) : OutcomesRead
    data object Denied : OutcomesRead
    data class Failed(val reason: Failure) : OutcomesRead
}
