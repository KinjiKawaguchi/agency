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

    @Test fun theReadNeedsAMemberOrgProgressAndAListedOrgWithoutNetwork() {
        for (guest in listOf(true, false)) for (offered in listOf(emptySet(), setOf("orgProgress"))) {
            val f = BudgetFixture(guest, offered); f.body = progress
            assertEquals(!guest && "orgProgress" in offered, f.funding.org("acme") is BudgetRead.Ready)
            assertEquals(if (!guest && "orgProgress" in offered) listOf("/api/orgs/acme/progress?days=7") else emptyList<String>(), f.paths)
        }
        val f = BudgetFixture()
        assertEquals(BudgetRead.Denied, f.funding.org("outside"))
        assertEquals(BudgetRead.Failed(Failure.INVALID_INPUT), f.funding.org("../acme"))
        assertTrue(f.paths.isEmpty())
    }

    @Test fun aRefusalIsRememberedForItsOrgOnly() {
        for (status in listOf(403, 404)) {
            val f = BudgetFixture(); f.status = status
            repeat(2) { assertEquals(BudgetRead.Denied, f.funding.org("acme")) }
            assertEquals(1, f.paths.size)
            f.status = 200; f.body = progress
            assertTrue(f.funding.org("lab") is BudgetRead.Ready)
            assertEquals(2, f.paths.size)
        }
    }

    @Test fun failuresNeverExposeNodeTextAndCanBeReadAgain() {
        for (status in listOf(302, 401, 429, 500, 503)) {
            val f = BudgetFixture(); f.status = status; f.body = "private node reason"
            val expected = BudgetRead.Failed(if (status in listOf(302, 401)) Failure.NOT_ADMITTED else Failure.REJECTED)
            assertEquals(expected, f.funding.org("acme"))
            assertFalse(f.funding.org("acme").toString().contains("private"))
            f.status = 200; f.body = progress
            assertTrue(f.funding.org("acme") is BudgetRead.Ready)
        }
        val f = BudgetFixture(); f.offline = true
        assertEquals(BudgetRead.Failed(Failure.TRANSPORT), f.funding.org("acme"))
        f.offline = false; f.body = "{\"funding\": {\"nodes\": []}, \"thresholds\": []}"
        assertEquals(BudgetRead.Failed(Failure.INVALID_RESPONSE), f.funding.org("acme"))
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
                "/api/orgs/acme/progress?days=7" -> progress
                else -> error("Unexpected route")
            })
        }, release)
        val funding = client.organizations().unitPage.funding!!
        assertTrue(funding.org("acme") is BudgetRead.Ready)
        assertEquals(listOf("/api/about", "/api/me", "/api/orgs/acme/progress?days=7"), calls)
    }
}
