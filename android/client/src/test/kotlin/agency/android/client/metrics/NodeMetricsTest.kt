package agency.android.client.metrics

import agency.android.client.fixture
import agency.android.client.node.*
import org.junit.Assert.*
import org.junit.Test

/** The node's measurements are asked once for a period, of the owner: a guest is not asked, a node that refuses the owner's route has none to give (and is not asked again), one that does not measure says so, a redirect is a sign-in end. */
class NodeMetricsTest {
    private val release = AppRelease("1.0.0", "1")
    private val body = """{"from":"2026-12-10T00:00:00Z","until":"2026-12-11T00:00:00Z","generatedAt":"2026-12-11T00:00:01Z","series":[]}"""
    private val asked = mutableListOf<String>()
    private fun me(guest: Boolean): String = fixture("me").let { if (guest) it.trimEnd().removeSuffix("}") + ""","guest":null}""" else it }
    private fun client(status: Int, answer: String = body, guest: Boolean = false) = NodeClient(NodeTransport { path, _, _ ->
        asked += path
        if (path == "/api/me") NodeResponse(200, me(guest)) else NodeResponse(status, answer)
    }, release)
    private fun failure(status: Int, answer: String = "") = try { client(status, answer).metrics(1); null } catch (failure: NodeFailure) { failure.reason }

    @Test fun thePeriodIsAskedOfTheOwnerByItsNumberOfDaysAndRead() {
        for (days in METRICS_PERIODS) {
            asked.clear()
            assertTrue(client(200).metrics(days) is MetricsRead.Ready)
            assertEquals(listOf("/api/me", "/api/metrics?days=$days"), asked)
        }
    }

    @Test fun aPeriodTheScreensDoNotOfferIsNotAsked() {
        for (days in listOf(0, 2, 31, -1)) assertThrows(IllegalArgumentException::class.java) { client(200).metrics(days) }
        assertTrue(asked.isEmpty())
    }

    @Test fun aGuestIsNotAskedAndIsToldDeniedForGood() {
        val guest = client(200, guest = true)
        assertEquals(MetricsRead.Denied, guest.metrics(1))
        assertEquals(MetricsRead.Denied, guest.metrics(7))
        assertEquals(listOf("/api/me"), asked)
    }

    @Test fun aRefusalIsRememberedForTheClientAndNothingIsAskedAgain() {
        val refused = client(403)
        assertEquals(MetricsRead.Denied, refused.metrics(1))
        val before = asked.size
        assertEquals(MetricsRead.Denied, refused.metrics(7))
        assertEquals(before, asked.size)
    }

    @Test fun aNodeThatDoesNotMeasureSaysSoAndIsAskedAgainForAnotherPeriod() {
        val node = client(404)
        assertEquals(MetricsRead.Unmeasured, node.metrics(1))
        asked.clear()
        assertEquals(MetricsRead.Unmeasured, node.metrics(7))
        assertEquals("/api/metrics?days=7", asked.last())
    }

    @Test fun aRedirectASignInPageAndAnyOtherStatusAreNotThat() {
        for (status in listOf(301, 302, 401)) assertEquals(status.toString(), Failure.NOT_ADMITTED, failure(status))
        for (status in listOf(400, 429, 500, 503)) assertEquals(status.toString(), Failure.REJECTED, failure(status))
        for (bad in listOf("null", "{}", "[]", "{")) assertEquals(bad, Failure.INVALID_RESPONSE, failure(200, bad))
    }
}
