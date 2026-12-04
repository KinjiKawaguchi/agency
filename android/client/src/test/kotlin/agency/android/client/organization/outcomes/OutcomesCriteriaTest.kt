package agency.android.client.organization.outcomes

import agency.android.client.inbox.*
import agency.android.client.node.*
import org.junit.Assert.*
import org.junit.Test

/** The owner's measured numbers never turn an unreadable answer into an empty series. */
class OutcomesCriteriaTest {
    @Test fun ownerCapabilityAndOrgGateTheNinetyDayRead() {
        for (f in listOf(OutcomesFixture(guest = true), OutcomesFixture(capabilities = emptySet()))) {
            assertEquals(OutcomesRead.Denied, f.reader.read("acme")); assertTrue(f.paths.isEmpty())
        }
        val f = OutcomesFixture()
        assertEquals(OutcomesRead.Denied, f.reader.read("outside"))
        assertEquals(OutcomesRead.Failed(Failure.INVALID_INPUT), f.reader.read("../acme"))
        assertTrue(f.paths.isEmpty())
        assertTrue(f.reader.read("acme") is OutcomesRead.Ready)
        assertEquals(listOf("/api/orgs/acme/outcomes?days=90"), f.paths)
    }
    @Test fun deniedReadsStopOnlyForThatOrgAndSession() {
        for (status in listOf(403, 404)) {
            val f = OutcomesFixture(); f.status = status
            repeat(2) { assertEquals(OutcomesRead.Denied, f.reader.read("acme")) }
            assertEquals(1, f.paths.size)
            f.status = 200
            assertTrue(f.reader.read("other") is OutcomesRead.Ready)
            assertTrue(OutcomesFixture().reader.read("acme") is OutcomesRead.Ready)
        }
    }
    @Test fun failuresAreDistinctAndRetryableWithoutTheNodeText() {
        for (status in listOf(302, 401, 429, 500, 503)) {
            val f = OutcomesFixture(); f.status = status; f.body = "private"
            assertEquals(OutcomesRead.Failed(if (status in listOf(302, 401)) Failure.NOT_ADMITTED else Failure.REJECTED), f.reader.read("acme"))
            f.status = 200; f.body = null
            assertTrue(f.reader.read("acme") is OutcomesRead.Ready)
        }
        val f = OutcomesFixture(); f.offline = true
        assertEquals(OutcomesRead.Failed(Failure.TRANSPORT), f.reader.read("acme"))
    }
    @Test fun datesValuesAndSeriesAreValidatedWithoutInventingMissingDays() {
        val f = OutcomesFixture()
        val answer = (f.reader.read("acme") as OutcomesRead.Ready).value
        assertEquals(90, answer.days); assertEquals(2, answer.series.single().points.size)
        assertEquals(-2.5, answer.series.single().points.first().value, 0.0)
        assertEquals("2026-11-30", answer.series.single().points.last().date)
        assertEquals("2026-09-01", answer.series.single().before?.date)
        for (bad in listOf(
            outcomesBody().replace("\"acme\"", "\"wrong\""),
            outcomesBody().replace("\"days\":90", "\"days\":89"),
            outcomesBody().replace("2026-09-02", "2026-09-03"),
            outcomesBody().replace("2026-11-30", "2026-11-31"),
            outcomesBody().replace("-2.5", "\"2\""),
            outcomesBody().replace("-2.5", "1e999"),
            outcomesBody().replace("2026-09-01", "2026-09-04"),
            outcomesBody().replace("2026-09-03", "2026-11-30"),
            outcomesBody().replace("\"series\":[", "\"series\":null,\"unused\":[")
        )) { f.body = bad; assertEquals(bad, OutcomesRead.Failed(Failure.INVALID_RESPONSE), f.reader.read("acme")) }
    }
    @Test fun emptyAndUnknownUnitsArePreserved() {
        val f = OutcomesFixture()
        f.body = outcomesBody().replace("\"count\"", "\"future\"")
        assertEquals("future", (f.reader.read("acme") as OutcomesRead.Ready).value.series.single().kpi.unit)
        f.body = outcomesBody(series = "")
        assertTrue((f.reader.read("acme") as OutcomesRead.Ready).value.series.isEmpty())
        f.body = outcomesBody(points = "")
        assertTrue((f.reader.read("acme") as OutcomesRead.Ready).value.series.single().points.isEmpty())
    }
}

internal const val kpi = """{"id":"sales","label":"Sales","kind":"business","unit":"count","goodWhen":"higher"}"""
internal const val points = """{"date":"2026-09-03","value":-2.5},{"date":"2026-11-30","value":0}"""
internal fun outcomesBody(points: String = agency.android.client.organization.outcomes.points,
    series: String = """{"kpi":$kpi,"points":[$points],"before":{"date":"2026-09-01","value":2}}""") =
    """{"org":"acme","days":90,"from":"2026-09-02","until":"2026-11-30","generatedAt":"2026-11-30T00:00:00Z","series":[$series]}"""
internal class OutcomesFixture(guest: Boolean = false, capabilities: Set<String> = setOf("outcomes")) {
    val paths = mutableListOf<String>()
    var status = 200
    var body: String? = null
    var offline = false
    val reader = OutcomesClient(capabilities, Me(Account("owner", "Owner"),
        listOf(Org("acme", "Acme", emptyList()), Org("other", "Other", emptyList())), emptyList(), guest)) { path ->
        paths.add(path)
        if (offline) throw NodeFailure(Failure.TRANSPORT)
        NodeResponse(status, body ?: outcomesBody().replace("acme", path.split('/')[3]))
    }
}
