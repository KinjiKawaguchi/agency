package agency.android.client.metrics

import agency.android.client.node.Failure
import agency.android.client.node.NodeFailure
import org.junit.Assert.*
import org.junit.Test

/** The node's measurements are read whole before anything is drawn: what the numbers deny refuses the answer, and what is left out stays out (never a zero in its place). */
class MetricsReaderTest {
    private val buckets = "[0,0,5,3,2,0,0,0,0,0,0,0,0,0,0]"
    private fun series(
        kind: String = "serve", name: String = "GET /api/me", count: String = "10", errors: String = "1", bucketList: String = buckets, extra: String = ""","p50Ms":5,"p95Ms":10,"p99Ms":10""",
        inNodeRead: String = "true", hours: String = "",
    ) = """{"kind":"$kind","name":"$name","status":"2xx","group":"me","isInNodeRead":$inNodeRead,"count":$count,"errors":$errors,"sumMs":42.5,"buckets":$bucketList$extra$hours}"""
    private fun answer(series: String = series(), extra: String = "", from: String = "2026-12-10T00:00:00Z") =
        """{"from":"$from","until":"2026-12-11T00:00:00Z","generatedAt":"2026-12-11T00:00:01Z","series":[$series]$extra}"""
    private fun refused(body: String) { try { readMetrics(body); fail("read: $body") } catch (failure: NodeFailure) { assertEquals(Failure.INVALID_RESPONSE, failure.reason) } }

    @Test fun anAnswerIsReadWithItsSeriesBudgetAndObjectives() {
        val metrics = readMetrics(answer(extra = ""","budget":{"inNodeReadP95Ms":50},"objectives":[{"group":"me","p95Ms":50,"state":"met","measuredP95Ms":10},{"group":"desk","p95Ms":80,"state":"notMet"}]"""))
        assertEquals(50.0, metrics.budgetInNodeReadP95Ms!!, 0.0)
        assertEquals(listOf(ObjectiveState.MET, ObjectiveState.NOT_MET), metrics.objectives.map { it.state })
        assertEquals(listOf(10.0, null), metrics.objectives.map { it.measuredP95Ms })
        val one = metrics.series.single()
        assertEquals(SeriesKind.SERVE, one.kind); assertEquals("GET /api/me", one.name); assertEquals(10L, one.count); assertEquals(1L, one.errors)
        assertEquals(42.5, one.sumMs, 0.0); assertEquals(listOf(5.0, 10.0, 10.0), listOf(one.p50Ms, one.p95Ms, one.p99Ms)); assertTrue(one.isInNodeRead)
        assertEquals(java.time.Instant.parse("2026-12-10T00:00:00Z"), metrics.from)
    }

    @Test fun whatTheNodeLeavesOutStaysOutAndIsNeverFilledIn() {
        val metrics = readMetrics(answer(series(extra = "")))
        assertNull(metrics.budgetInNodeReadP95Ms)
        assertTrue(metrics.objectives.isEmpty())
        assertEquals(listOf<Double?>(null, null, null), metrics.series.single().let { listOf(it.p50Ms, it.p95Ms, it.p99Ms) })
        assertTrue(metrics.series.single().byHour.isEmpty())
        assertNull(readMetrics(answer(extra = ""","budget":null""")).budgetInNodeReadP95Ms)
        assertNull(readMetrics(answer(series(extra = ""","p50Ms":null"""))).series.single().p50Ms)
    }

    @Test fun aSeriesOfAKindNobodyKnowsIsLeftOutAndAStateNobodyKnowsIsUnknown() {
        assertEquals(listOf("GET /a"), readMetrics(answer("${series(name = "GET /a")},${series(kind = "weather")}")).series.map { it.name })
        assertEquals(ObjectiveState.UNKNOWN, readMetrics(answer(extra = ""","objectives":[{"group":"me","p95Ms":5,"state":"soaring"}]""")).objectives.single().state)
        assertEquals(ObjectiveState.UNKNOWN, readMetrics(answer(extra = ""","objectives":[{"group":"me","p95Ms":5,"state":7}]""")).objectives.single().state)
        assertEquals(ObjectiveState.UNDETERMINED, readMetrics(answer(extra = ""","objectives":[{"group":"me","p95Ms":5,"state":"undetermined"}]""")).objectives.single().state)
        assertEquals(setOf(SeriesKind.SERVE, SeriesKind.CALL, SeriesKind.CLIENT), readMetrics(answer("${series()},${series(kind = "call")},${series(kind = "client")}")).series.map { it.kind }.toSet())
    }

    @Test fun aCallsPeerIsReadAndARouteHasNone() {
        val call = series(kind = "call", extra = ",\"peer\":\"other.example\"")
        assertEquals(listOf("other.example", null), readMetrics(answer("$call,${series()}")).series.map { it.peer })
        refused(answer(series(extra = ",\"peer\":\"\"")))
    }

    @Test fun onlyAServeSeriesCanBeAnInNodeRead() {
        assertFalse(readMetrics(answer(series(kind = "call"))).series.single().isInNodeRead)
        assertFalse(readMetrics(answer(series(inNodeRead = "false"))).series.single().isInNodeRead)
        assertFalse(readMetrics(answer(series(inNodeRead = "\"true\""))).series.single().isInNodeRead)
    }

    @Test fun bucketsThatDenyTheCountRefuseTheWholeAnswer() {
        refused(answer(series(count = "11")))
        refused(answer(series(count = "9")))
        refused(answer(series(bucketList = "[10]")))
        refused(answer(series(bucketList = "[0,0,5,3,2,0,0,0,0,0,0,0,0,0,0,0]")))
        refused(answer(series(count = "10", errors = "11")))
    }

    @Test fun everyCallMayHaveFailedButNoMoreThanEveryCall() {
        assertEquals(10L, readMetrics(answer(series(count = "10", errors = "10"))).series.single().errors)
        assertEquals(0L, readMetrics(answer(series(count = "0", errors = "0", bucketList = "[0,0,0,0,0,0,0,0,0,0,0,0,0,0,0]"))).series.single().count)
    }

    @Test fun aNumberThatIsNotAFiniteNonNegativeOneRefusesTheAnswer() {
        refused(answer(series(count = "-1", bucketList = "[0,0,0,0,0,0,0,0,0,0,0,0,0,0,0]")))
        refused(answer(series(count = "10.5")))
        refused(answer(series(count = "\"10\"")))
        refused(answer(series(extra = ""","p95Ms":-1""")))
        refused(answer(series(extra = ""","p95Ms":"fast"""")))
        refused(answer(series().replace("\"sumMs\":42.5", "\"sumMs\":-0.5")))
        refused(answer(extra = ""","budget":{"inNodeReadP95Ms":-3}"""))
        refused(answer(extra = ""","objectives":[{"group":"me","p95Ms":-5,"state":"met"}]"""))
        refused(answer(series(count = "1e400", bucketList = buckets)))
    }

    @Test fun anAnswerThatIsNotTheShapeOfOneIsRefused() {
        for (bad in listOf("null", "[]", "{", "{}", """{"from":"2026-12-10T00:00:00Z"}""")) refused(bad)
        refused(answer(from = "yesterday"))
        refused("""{"from":"2026-12-10T00:00:00Z","until":"2026-12-11T00:00:00Z","generatedAt":"2026-12-11T00:00:01Z","series":{"x":1}}""")
        refused(answer(extra = ""","objectives":{"a":1}"""))
        refused("""{"from":"2026-12-10T00:00:00Z","until":"2026-12-11T00:00:00Z","generatedAt":"2026-12-11T00:00:01Z"}""")
        refused(answer(series().replace("\"name\":\"GET /api/me\"", "\"name\":\"\"")))
        refused(answer(series().replace("\"group\":\"me\"", "\"group\":7")))
        refused(answer("1"))
    }

    @Test fun hoursAreReadWithTheirOwnBucketsCheckedAndNoHourIsRepeated() {
        val hour = { at: String, count: Int, hourBuckets: String? -> """{"hour":"$at","count":$count,"errors":0,"p95Ms":10""" + (hourBuckets?.let { ""","buckets":$it""" } ?: "") + "}" }
        val ok = readMetrics(answer(series(hours = ""","byHour":[${hour("2026-12-10T08:00:00Z", 10, buckets)},${hour("2026-12-10T09:00:00Z", 4, null)}]""")))
        assertEquals(listOf(10L, 4L), ok.series.single().byHour.map { it.count })
        assertNull(ok.series.single().byHour[1].buckets)
        refused(answer(series(hours = ""","byHour":[${hour("2026-12-10T08:00:00Z", 11, buckets)}]""")))
        refused(answer(series(hours = ""","byHour":[${hour("2026-12-10T08:00:00Z", 10, "[10]")}]""")))
        refused(answer(series(hours = ""","byHour":[${hour("2026-12-10T08:00:00Z", 10, buckets)},${hour("2026-12-10T08:00:00Z", 10, buckets)}]""")))
        refused(answer(series(hours = ""","byHour":[{"hour":"2026-12-10T08:00:00Z","count":2,"errors":3}]""")))
        refused(answer(series(hours = ""","byHour":[{"hour":"soon","count":2,"errors":0}]""")))
    }

    @Test fun listsLongerThanTheirBoundsAreRefusedAndTheBoundItselfIsRead() {
        val many = { n: Int -> (1..n).joinToString(",") { series(name = "GET /r$it") } }
        assertEquals(MOST_SERIES, readMetrics(answer(many(MOST_SERIES))).series.size)
        refused(answer(many(MOST_SERIES + 1)))
        val objectives = { n: Int -> (1..n).joinToString(",") { """{"group":"g$it","p95Ms":5,"state":"met"}""" } }
        assertEquals(MOST_OBJECTIVES, readMetrics(answer(extra = ""","objectives":[${objectives(MOST_OBJECTIVES)}]""")).objectives.size)
        refused(answer(extra = ""","objectives":[${objectives(MOST_OBJECTIVES + 1)}]"""))
    }

    @Test fun aNameSomeoneElseWroteIsMadePrintableAndCut() {
        val shown = readMetrics(answer(series(name = "GET /a\\u202eb"))).series.single().name
        assertEquals("GET /a?b", shown)
        val long = readMetrics(answer(series(name = "x".repeat(MOST_NAME + 50)))).series.single().name
        assertEquals(MOST_NAME, long.length)
    }
}
