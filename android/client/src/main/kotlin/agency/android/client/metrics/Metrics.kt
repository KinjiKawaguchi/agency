package agency.android.client.metrics

import java.time.Instant

/** The fixed upper bounds, in milliseconds, of the first 14 buckets of a series; the 15th holds what is slower. */
val BUCKET_BOUNDS_MS: List<Int> = listOf(1, 2, 5, 10, 25, 50, 100, 250, 500, 1000, 2500, 5000, 10_000, 30_000)
val BUCKET_COUNT: Int = BUCKET_BOUNDS_MS.size + 1

/** The periods the node's measurements are asked for, in days: the node's own limits are 1 to 30, and these are the ones the screens offer. */
val METRICS_PERIODS: List<Int> = listOf(1, 7, 30)

/** What a series measures: the node answering a request (`SERVE`), the node's own call to another place (`CALL`), or what a client waited for (`CLIENT`). A kind this client does not know is left out of the answer. */
enum class SeriesKind { SERVE, CALL, CLIENT }

/** One hour of a series. [p95Ms] is the upper bound of the bucket the hour's 95th percentile falls in, and is none when it is beyond the last bucket. */
data class HourSeries(val hour: Instant, val count: Long, val errors: Long, val p95Ms: Double?, val buckets: List<Long>?)

/** One kind, name and status of what the node measured, with its counts and the bounds of the buckets they fall in. */
data class LatencySeries(
    val kind: SeriesKind,
    /** A route template or a fixed phrase, never a path with values; made printable. */
    val name: String,
    val status: String,
    /** The route group the node says, or the first word of a call. */
    val group: String,
    /** The other place a call went to; none for a route. */
    val peer: String?,
    val client: String?,
    /** Whether the node answers this route from its own state alone; only a `SERVE` series can. */
    val isInNodeRead: Boolean,
    val count: Long,
    val errors: Long,
    val sumMs: Double,
    /** [BUCKET_COUNT] counts that add up to [count]. */
    val buckets: List<Long>,
    val p50Ms: Double?,
    val p95Ms: Double?,
    val p99Ms: Double?,
    /** Oldest first; none for a range of more than 7 days, where the node gives the totals only. */
    val byHour: List<HourSeries>,
)

/** Whether a response time the node's operator set for a route group held, as the node says it; a state this client does not know is [UNKNOWN]. */
enum class ObjectiveState { MET, NOT_MET, UNDETERMINED, UNKNOWN }

data class Objective(val group: String, val p95Ms: Double, val state: ObjectiveState, val measuredP95Ms: Double?)

/** The node's measurements of itself over a period. [budgetInNodeReadP95Ms] is the p95 an in-node read must keep, none when the node says none. */
data class Metrics(
    val from: Instant, val until: Instant, val generatedAt: Instant,
    val budgetInNodeReadP95Ms: Double?, val objectives: List<Objective>, val series: List<LatencySeries>,
)

/** What asking the node for its measurements came to: the node gave them, does not measure (404), or does not give them to this member (403, the owner's alone). */
sealed interface MetricsRead {
    data class Ready(val metrics: Metrics) : MetricsRead
    data object Unmeasured : MetricsRead
    data object Denied : MetricsRead
}
