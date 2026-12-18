package agency.android.settings.speed

import agency.android.client.metrics.BUCKET_COUNT
import agency.android.client.metrics.LatencySeries
import agency.android.client.metrics.SeriesKind
import org.junit.Assert.*
import org.junit.Test

/** What the screen works out of the node's series: percentiles read from added buckets (never averaged), rows by group and route, and the verdict against the budget. */
class LatencyTest {
    /** Buckets 0..14 are at most 1, 2, 5, 10, 25, 50, 100, 250, 500, 1000, 2500, 5000, 10000, 30000 ms, and slower. */
    private fun at(vararg counts: Pair<Int, Long>): List<Long> = List(BUCKET_COUNT) { index -> counts.firstOrNull { it.first == index }?.second ?: 0L }
    private fun series(
        name: String, group: String = "me", buckets: List<Long>, kind: SeriesKind = SeriesKind.SERVE, inNodeRead: Boolean = true, errors: Long = 0, peer: String? = null,
    ) = LatencySeries(kind, name, "2xx", group, peer, null, inNodeRead && kind == SeriesKind.SERVE, buckets.sum(), errors, 0.0, buckets, null, null, null, emptyList())

    @Test fun aPercentileIsTheUpperBoundOfTheBucketOfItsNearestRank() {
        val buckets = at(2 to 50L, 6 to 45L, 9 to 5L)
        assertEquals(Bound.AtMost(5), percentileOf(buckets, 50))
        assertEquals(Bound.AtMost(100), percentileOf(buckets, 95))
        assertEquals(Bound.AtMost(1000), percentileOf(buckets, 99))
        assertEquals(Bound.AtMost(5), percentileOf(buckets, 1))
    }

    @Test fun theRankDoesNotMoveByARoundingOfAProduct() {
        // 100 durations: the 95th is the 95th, not the 96th that 95.00000000000001 would round up to.
        assertEquals(Bound.AtMost(5), percentileOf(at(2 to 95L, 6 to 5L), 95))
        assertEquals(Bound.AtMost(100), percentileOf(at(2 to 94L, 6 to 6L), 95))
        assertEquals(Bound.AtMost(5), percentileOf(at(2 to 1L), 99))
    }

    @Test fun theRankIsRoundedUpNotDown() {
        // 101 durations: the 1st percentile is the ceil(1.01) = 2nd, which is in the second bucket the durations fill.
        assertEquals(Bound.AtMost(5), percentileOf(at(0 to 1L, 2 to 100L), 1))
        assertEquals(Bound.AtMost(1), percentileOf(at(0 to 2L, 2 to 99L), 1))
    }

    @Test fun whatIsSlowerThanTheLastBoundIsBeyondAndNoDurationsIsNone() {
        assertEquals(Bound.Beyond, percentileOf(at(14 to 3L), 50))
        assertEquals(Bound.AtMost(30_000), percentileOf(at(13 to 3L), 99))
        assertNull(percentileOf(at(), 50))
    }

    @Test fun severalSeriesAreAddedBucketByBucketAndTheirOwnPercentilesAreNotAveraged() {
        val fast = series("GET /a", buckets = at(0 to 90L))
        val slow = series("GET /b", buckets = at(9 to 10L))
        val row = rowOf("together", listOf(fast, slow))
        assertEquals(100L, row.count)
        assertEquals(Bound.AtMost(1), row.p50)
        assertEquals(Bound.AtMost(1000), row.p95)
        assertEquals(Bound.AtMost(1000), row.p99)
        assertEquals(listOf(3L, 0L), rowOf("e", listOf(series("a", buckets = at(0 to 1L), errors = 1), series("b", buckets = at(0 to 1L), errors = 2))).let { listOf(it.errors, 0L) })
    }

    @Test fun groupsAreBusiestFirstAndEachHasItsRoutesAndASeriesWithNoCallIsNoRow() {
        val list = listOf(
            series("GET /a", group = "desk", buckets = at(0 to 5L)), series("GET /a", group = "desk", buckets = at(1 to 5L)), series("GET /b", group = "desk", buckets = at(0 to 1L)),
            series("GET /c", group = "teams", buckets = at(0 to 20L)), series("GET /z", group = "none", buckets = at()),
            series("call", group = "github", buckets = at(0 to 99L), kind = SeriesKind.CALL),
        )
        val groups = groupsOf(list, SeriesKind.SERVE)
        assertEquals(listOf("teams", "desk"), groups.map { it.row.key })
        assertEquals(listOf("GET /a", "GET /b"), groups[1].routes.map { it.key })
        assertEquals(11L, groups[1].row.count)
        assertEquals(10L, groups[1].routes.first().count)
        assertEquals(listOf("github"), groupsOf(list, SeriesKind.CALL).map { it.row.key })
    }

    @Test fun groupsOfTheSameCountAreInNameOrderAndACallIsToldApartByItsPeer() {
        val list = listOf(series("x", group = "b", buckets = at(0 to 3L)), series("x", group = "a", buckets = at(0 to 3L)))
        assertEquals(listOf("a", "b"), groupsOf(list, SeriesKind.SERVE).map { it.row.key })
        val calls = listOf(
            series("call github", group = "github", buckets = at(0 to 1L), kind = SeriesKind.CALL, peer = "one"),
            series("call github", group = "github", buckets = at(0 to 2L), kind = SeriesKind.CALL, peer = "two"),
        )
        assertEquals(listOf("call github (two)", "call github (one)"), groupsOf(calls, SeriesKind.CALL).single().routes.map { it.key })
    }

    @Test fun theBudgetIsWithinOverOrUndeterminedByTheBucketOfTheP95() {
        assertEquals(Verdict.Within, verdictOf(Bound.AtMost(100), 100.0))
        assertEquals(Verdict.Within, verdictOf(Bound.AtMost(50), 100.0))
        assertEquals(Verdict.Over, verdictOf(Bound.AtMost(250), 100.0))
        assertEquals(Verdict.Undetermined, verdictOf(Bound.AtMost(250), 200.0))
        assertEquals(Verdict.Over, verdictOf(Bound.Beyond, 100.0))
        assertEquals(Verdict.Undetermined, verdictOf(Bound.Beyond, 40_000.0))
        assertEquals(Verdict.Over, verdictOf(Bound.AtMost(2), 1.0))
        assertEquals(Verdict.Within, verdictOf(Bound.AtMost(1), 1.0))
        assertNull(verdictOf(null, 100.0))
    }

    @Test fun onlyInNodeReadsOfTheServeKindAreTheReadsAndTheOnesOverTheBudgetAreNamed() {
        val list = listOf(
            series("GET /fast", buckets = at(2 to 10L)), series("GET /slow", buckets = at(8 to 10L)),
            series("POST /write", buckets = at(10 to 10L), inNodeRead = false), series("call", buckets = at(10 to 10L), kind = SeriesKind.CALL), series("GET /none", buckets = at()),
        )
        assertEquals(20L, inNodeReads(list)?.count)
        assertEquals(listOf("GET /slow"), readsOverBudget(list, 100.0).map { it.key })
        assertNull(inNodeReads(listOf(series("POST /write", buckets = at(10 to 10L), inNodeRead = false))))
        assertTrue(readsOverBudget(list, 1000.0).isEmpty())
    }
}
