package agency.android.client.organization.budget

import agency.android.client.about
import agency.android.client.fixture
import agency.android.client.node.*
import agency.android.client.release
import org.junit.Assert.*
import org.junit.Test

/** Criteria for #2836: the owner's funding is asked only where it may be, and each route's refusal stays its own. */
class FundingClientTest {
    private val progress = sample("progress.sample.json")
    private val overview = """{"nodes":[{"node":{"origin":"https://alice.example","label":"alice"},"isHome":true,"state":"read","sources":[]}]}"""

    @Test fun aGuestIsNotAskedAndTheOrgReadNeedsOrgProgressAndAListedOrg() {
        val guest = BudgetFixture(guest = true)
        assertEquals(BudgetRead.Denied, guest.funding.access())
        assertEquals(BudgetRead.Denied, guest.funding.org("acme"))
        assertTrue(guest.paths.isEmpty())
        val older = BudgetFixture(capabilities = emptySet()); older.body = overview
        assertFalse(older.funding.offersOrgProgress)
        assertEquals(BudgetRead.Denied, older.funding.org("acme"))
        assertEquals(BudgetRead.Ready(Unit), older.funding.access())
        assertEquals(listOf("/api/funding"), older.paths)
        val f = BudgetFixture()
        assertTrue(f.funding.offersOrgProgress)
        assertEquals(BudgetRead.Denied, f.funding.org("outside"))
        assertEquals(BudgetRead.Failed(Failure.INVALID_INPUT), f.funding.org("../acme"))
        assertTrue(f.paths.isEmpty())
    }

    @Test fun theRoutesAskTheirOwnPaths() {
        val f = BudgetFixture(); f.body = overview
        f.funding.access(); f.body = progress; f.funding.org("acme")
        assertEquals(listOf("/api/funding", "/api/orgs/acme/progress?days=7"), f.paths)
    }

    @Test fun aRefusalIsRememberedForItsRouteAndOrgOnly() {
        for (status in listOf(403, 404)) {
            val f = BudgetFixture(); f.status = status
            repeat(2) { assertEquals(BudgetRead.Denied, f.funding.access()) }
            repeat(2) { assertEquals(BudgetRead.Denied, f.funding.org("acme")) }
            assertEquals(2, f.paths.size)
            f.status = 200; f.body = progress
            assertTrue(f.funding.org("lab") is BudgetRead.Ready)
            assertEquals(3, f.paths.size)
        }
    }

    @Test fun failuresNeverExposeNodeTextAndCanBeReadAgain() {
        for (status in listOf(302, 401, 429, 500, 503)) {
            val f = BudgetFixture(); f.status = status; f.body = "private node reason"
            val expected = BudgetRead.Failed(if (status in listOf(302, 401)) Failure.NOT_ADMITTED else Failure.REJECTED)
            assertEquals(expected, f.funding.access())
            assertEquals(expected, f.funding.org("acme"))
            assertFalse(f.funding.org("acme").toString().contains("private"))
            f.status = 200; f.body = overview
            assertEquals(BudgetRead.Ready(Unit), f.funding.access())
            f.body = progress
            assertTrue(f.funding.org("acme") is BudgetRead.Ready)
        }
        val f = BudgetFixture(); f.offline = true
        assertEquals(BudgetRead.Failed(Failure.TRANSPORT), f.funding.access())
        assertEquals(BudgetRead.Failed(Failure.TRANSPORT), f.funding.org("acme"))
        f.offline = false; f.body = "{\"nodes\": []}"
        assertEquals(BudgetRead.Failed(Failure.INVALID_RESPONSE), f.funding.access())
    }

    @Test fun theSharedSampleIsReadAsTheNodeGaveIt() {
        val f = BudgetFixture(); f.body = progress
        assertEquals(BudgetRead.Ready(BudgetFunding(listOf(NodeFunding("https://alice.example", "alice", true, NodeFundingState.Read(listOf(
            FundingSource("max", "Max", FundingKind.SUBSCRIPTION, listOf(UsageWindow(WindowName.SEVEN_DAY, 62, "2026-11-27T00:00:00Z", null)),
                "2026-11-24T11:55:00Z", emptyList()))))), listOf(FundingThreshold("max", 80)))), f.funding.org("acme"))
    }

    @Test fun nodeClientMakesTheFundingPortThroughTheSameHomeTransport() {
        val calls = mutableListOf<String>()
        val client = NodeClient(NodeTransport { path, _, posted ->
            calls.add(path); assertNull(posted)
            NodeResponse(200, when (path) {
                "/api/about" -> about.replace("\"deviceCustody\"", "\"orgProgress\"")
                "/api/me" -> fixture("me")
                "/api/funding" -> overview
                "/api/orgs/acme/progress?days=7" -> progress
                else -> error("Unexpected route")
            })
        }, release)
        val funding = client.organizations().funding!!
        assertEquals(BudgetRead.Ready(Unit), funding.access())
        assertTrue(funding.org("acme") is BudgetRead.Ready)
        assertEquals(listOf("/api/about", "/api/me", "/api/funding", "/api/orgs/acme/progress?days=7"), calls)
    }
}
