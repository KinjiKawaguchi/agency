package agency.android.client.organization.budget

import agency.android.client.about
import agency.android.client.fixture
import agency.android.client.node.*
import agency.android.client.release
import org.junit.Assert.*
import org.junit.Test

/** Criteria for #2285: each budget route is asked only where it is offered, and its refusal stays its own. */
class BudgetClientTest {
    private val team = sample("budget.sample.json")
    private val units = sample("unitbudgets.sample.json")

    @Test fun eachRouteNeedsAMemberItsCapabilityAndAListedOrgWithoutNetwork() {
        for (guest in listOf(true, false)) for (offered in listOf(emptySet(), setOf("budget"), setOf("unitBudgets"))) {
            val f = BudgetFixture(guest, offered)
            f.body = team
            val teamRead = f.client.team("acme", "app")
            f.body = units
            val unitsRead = f.client.units("acme")
            assertEquals(!guest && "budget" in offered, teamRead is BudgetRead.Ready)
            assertEquals(!guest && "unitBudgets" in offered, unitsRead is BudgetRead.Ready)
            if (teamRead == BudgetRead.Denied && unitsRead == BudgetRead.Denied) assertTrue(f.paths.isEmpty())
        }
        val f = BudgetFixture()
        assertEquals(BudgetRead.Denied, f.client.team("outside", "app"))
        assertEquals(BudgetRead.Denied, f.client.units("outside"))
        assertEquals(BudgetRead.Failed(Failure.INVALID_INPUT), f.client.team("acme", "../app"))
        assertEquals(BudgetRead.Failed(Failure.INVALID_INPUT), f.client.units("../acme"))
        assertTrue(f.paths.isEmpty())
    }

    @Test fun theRoutesAskTheirOwnPaths() {
        val f = BudgetFixture(); f.body = team
        f.client.team("acme", "app"); f.body = units; f.client.units("acme")
        assertEquals(listOf("/api/orgs/acme/teams/app/budget", "/api/orgs/acme/budget"), f.paths)
    }

    @Test fun aRefusalIsRememberedForItsRouteOrgAndTeamOnly() {
        for (status in listOf(403, 404)) {
            val f = BudgetFixture(); f.status = status
            repeat(2) { assertEquals(BudgetRead.Denied, f.client.team("acme", "app")) }
            repeat(2) { assertEquals(BudgetRead.Denied, f.client.units("acme")) }
            assertEquals(2, f.paths.size)
            f.status = 200; f.body = team
            assertTrue(f.client.team("acme", "site") is BudgetRead.Ready)
            assertTrue(f.client.team("lab", "app") is BudgetRead.Ready)
            f.body = units.replace("\"org\": \"acme\"", "\"org\": \"lab\"")
            assertTrue(f.client.units("lab") is BudgetRead.Ready)
            assertEquals(5, f.paths.size)
        }
    }

    @Test fun failuresNeverExposeNodeTextAndCanBeReadAgain() {
        for (status in listOf(302, 401, 429, 500, 503)) {
            val f = BudgetFixture(); f.status = status; f.body = "private node reason"
            val expected = BudgetRead.Failed(if (status in listOf(302, 401)) Failure.NOT_ADMITTED else Failure.REJECTED)
            assertEquals(expected, f.client.team("acme", "app"))
            assertEquals(expected, f.client.units("acme"))
            assertFalse(f.client.units("acme").toString().contains("private"))
            f.status = 200; f.body = team
            assertTrue(f.client.team("acme", "app") is BudgetRead.Ready)
            f.body = units
            assertTrue(f.client.units("acme") is BudgetRead.Ready)
        }
        val f = BudgetFixture(); f.offline = true
        assertEquals(BudgetRead.Failed(Failure.TRANSPORT), f.client.team("acme", "app"))
        assertEquals(BudgetRead.Failed(Failure.TRANSPORT), f.client.units("acme"))
        f.offline = false; f.body = units
        assertTrue(f.client.units("acme") is BudgetRead.Ready)
    }

    @Test fun theSharedSamplesAreReadAsTheNodeGaveThem() {
        val f = BudgetFixture(); f.body = team
        assertEquals(BudgetRead.Ready(TeamBudget("2026-11-23", BudgetPart(163.2, 200, BudgetState.WARNING, false),
            BudgetPart(311.0, 500, BudgetState.OK, true))), f.client.team("acme", "app"))
        f.body = units
        val answer = (f.client.units("acme") as BudgetRead.Ready).answer
        assertEquals(UnitBudget(null, 604.5, 1000, BudgetState.OK, true, null, false), answer.total)
        assertEquals(listOf("product", "dev", "app", "app-ios", "web", "studio", "labs"), answer.units.map { it.unit })
        assertEquals(UnitBudget("dev", 430.25, 500, BudgetState.WARNING, false, 600, true), answer.units[1])
        // No budget is not a budget of $0: the row has neither a cap nor a state.
        assertEquals(UnitBudget("app-ios", 40.0, null, null, false, null, false), answer.units[3])
        assertEquals(UnitBudget("studio", 0.0, null, null, false, null, false), answer.units[5])
        assertEquals("2026-11-30" to "2026-12-02T10:00:00Z", answer.weekStart to answer.generatedAt)
    }

    @Test fun nodeClientMakesTheBudgetPortThroughTheSameHomeTransport() {
        val calls = mutableListOf<String>()
        val client = NodeClient(NodeTransport { path, _, posted ->
            calls.add(path); assertNull(posted)
            NodeResponse(200, when (path) {
                "/api/about" -> about.replace("\"deviceCustody\"", "\"budget\",\"unitBudgets\"")
                "/api/me" -> fixture("me")
                "/api/orgs/acme/teams/app/budget" -> team
                "/api/orgs/acme/budget" -> units
                else -> error("Unexpected route")
            })
        }, release)
        val budgets = client.organizations().unitPage.budgets!!
        assertTrue(budgets.team("acme", "app") is BudgetRead.Ready)
        assertTrue(budgets.units("acme") is BudgetRead.Ready)
        assertEquals(listOf("/api/about", "/api/me", "/api/orgs/acme/teams/app/budget", "/api/orgs/acme/budget"), calls)
    }
}
