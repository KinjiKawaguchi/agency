package agency.android.settings.speed

import agency.android.client.metrics.BUCKET_BOUNDS_MS
import agency.android.client.metrics.BUCKET_COUNT
import agency.android.client.metrics.LatencySeries
import agency.android.client.metrics.SeriesKind

/**
 * What the screen works out of the node's series: the percentile of several series put together, the rows by route group and by route, and whether in-node reads keep the budget. A percentile
 * is always the upper bound of a bucket, as the node gives it, and a series' own percentiles are never averaged: buckets are added, and the percentile is read from the sum, as the node reads
 * it from one.
 */
sealed interface Bound {
    /** At most this many milliseconds: the upper bound of the bucket the percentile falls in. */
    data class AtMost(val ms: Int) : Bound

    /** Slower than the last bound. */
    data object Beyond : Bound
}

/**
 * Nearest rank, as the node reads it: the `ceil(n × percent / 100)`-th duration, given as its bucket's upper bound; none when there are no durations. Integers all the way, so that no rounding
 * of a product can move the rank. With at least one duration and a percent of at least 1 the rank is at least 1.
 */
fun percentileOf(buckets: List<Long>, percent: Int): Bound? {
    val total = buckets.sum()
    if (total == 0L) return null
    val rank = (total * percent + 99) / 100
    var seen = 0L
    for ((index, inBucket) in buckets.withIndex()) {
        seen += inBucket
        if (seen >= rank) return BUCKET_BOUNDS_MS.getOrNull(index)?.let { Bound.AtMost(it) } ?: Bound.Beyond
    }
    return Bound.Beyond
}

/** What a row is named (a route group, a route template, or a call), its counts, and the percentiles of its series put together. */
data class Row(val key: String, val count: Long, val errors: Long, val p50: Bound?, val p95: Bound?, val p99: Bound?)

/** A route group and the routes in it. */
data class GroupRow(val row: Row, val routes: List<Row>)

private fun sumBuckets(series: List<LatencySeries>): List<Long> =
    List(BUCKET_COUNT) { index -> series.sumOf { it.buckets[index] } }

fun rowOf(key: String, series: List<LatencySeries>): Row {
    val buckets = sumBuckets(series)
    return Row(key, series.sumOf { it.count }, series.sumOf { it.errors }, percentileOf(buckets, 50), percentileOf(buckets, 95), percentileOf(buckets, 99))
}

private fun byBusiest(rows: List<Row>): List<Row> = rows.sortedWith(compareByDescending<Row> { it.count }.thenBy { it.key })

/** A call is told apart by the peer it went to; a route has no peer. */
private fun routeKey(series: LatencySeries): String = series.peer?.let { "${series.name} ($it)" } ?: series.name

/** The series of one kind by route group, each group with its routes (statuses and clients put together), busiest first. A series with no call is not a row. */
fun groupsOf(series: List<LatencySeries>, kind: SeriesKind): List<GroupRow> =
    series.filter { it.kind == kind && it.count > 0 }.groupBy { it.group }
        .map { (group, members) -> GroupRow(rowOf(group, members), byBusiest(members.groupBy(::routeKey).map { (key, parts) -> rowOf(key, parts) })) }
        .sortedWith(compareByDescending<GroupRow> { it.row.count }.thenBy { it.row.key })

sealed interface Verdict {
    data object Within : Verdict
    data object Over : Verdict
    data object Undetermined : Verdict
}

/** The upper bound of the bucket before the one that ends at [bound]; the percentile is above it. 0 for the first bucket, and the last bound for what is beyond them. */
private fun lowerBoundOf(bound: Bound): Int = when (bound) {
    Bound.Beyond -> BUCKET_BOUNDS_MS.last()
    is Bound.AtMost -> BUCKET_BOUNDS_MS.indexOf(bound.ms).let { index -> if (index <= 0) 0 else BUCKET_BOUNDS_MS[index - 1] }
}

/**
 * The budget is a test of the p95 against a bound, and a p95 is known only as the bucket it lies in: it is within the budget when the bucket's upper bound is, over it when even the bucket's
 * lower bound is, and when the budget falls inside the bucket it cannot be told. (With the budget at a bucket's edge, as 100 ms is, it can always be told.)
 */
fun verdictOf(p95: Bound?, budgetMs: Double): Verdict? {
    if (p95 == null) return null
    if (p95 is Bound.AtMost && p95.ms <= budgetMs) return Verdict.Within
    return if (lowerBoundOf(p95) >= budgetMs) Verdict.Over else Verdict.Undetermined
}

private fun inNodeSeries(series: List<LatencySeries>) = series.filter { it.kind == SeriesKind.SERVE && it.isInNodeRead && it.count > 0 }

/** Every in-node read put together, for the budget; none when none was measured. */
fun inNodeReads(series: List<LatencySeries>): Row? = inNodeSeries(series).takeIf { it.isNotEmpty() }?.let { rowOf("in-node reads", it) }

/** Each in-node read route's own row with the verdict: which of them breaks the budget. */
fun readsOverBudget(series: List<LatencySeries>, budgetMs: Double): List<Row> =
    byBusiest(inNodeSeries(series).groupBy(::routeKey).map { (key, parts) -> rowOf(key, parts) }).filter { verdictOf(it.p95, budgetMs) == Verdict.Over }
