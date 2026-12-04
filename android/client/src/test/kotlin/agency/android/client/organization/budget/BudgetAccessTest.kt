package agency.android.client.organization.budget

import agency.android.client.node.Failure
import org.junit.Assert.*
import org.junit.Test

/** Criteria for #2285: access belongs to a route and an admitted session, never a guessed amount. */
class BudgetAccessTest {
    @Test fun capabilitiesIndependentlyGateEachRouteWithoutNetwork() {
        for (cap in listOf("budget", "unitBudgets", "orgProgress")) {
            val f = BudgetFixture(capabilities = setOf(cap))
            val results = f.all()
            val index = listOf("unitBudgets", "budget", "orgProgress").indexOf(cap)
            results.forEachIndexed { i, value ->
                if (i == index) assertTrue(value is BudgetRead.Ready) else assertEquals(BudgetRead.Denied, value)
            }
            assertEquals(1, f.paths.size)
        }
        val f = BudgetFixture()
        assertTrue(f.all().all { it is BudgetRead.Ready })
        assertEquals(listOf("/api/orgs/acme/budget", "/api/orgs/acme/teams/app/budget", "/api/orgs/acme/progress?days=7"), f.paths)
    }
    @Test fun guestsAndUnlistedOrgsNeverStartReads() {
        val guest = BudgetFixture(guest = true)
        assertEquals(List(3) { BudgetRead.Denied }, guest.all()); assertTrue(guest.paths.isEmpty())
        val f = BudgetFixture()
        assertEquals(List(3) { BudgetRead.Denied }, f.all("outside"))
        assertEquals(List(3) { BudgetRead.Failed(Failure.INVALID_INPUT) }, f.all("../acme"))
        assertEquals(BudgetRead.Failed(Failure.INVALID_INPUT), f.reader.team("acme", "../app"))
        assertTrue(f.paths.isEmpty())
    }
    @Test fun eachRefusalIsTerminalOnlyForThatRouteOrgAndSession() {
        for (status in listOf(403, 404)) for (index in 0..2) {
            val f = BudgetFixture(); f.status = status
            val reads = listOf({ f.reader.units("acme") }, { f.reader.team("acme", "app") }, { f.reader.funding("acme") })
            repeat(2) { assertEquals(BudgetRead.Denied, reads[index]()) }
            assertEquals(1, f.paths.size)
            f.status = 200
            assertEquals(2, f.all().count { it is BudgetRead.Ready })
            assertTrue(f.all("other").all { it is BudgetRead.Ready })
            assertTrue(f.reader.team("acme", "site") is BudgetRead.Ready)
            assertTrue(BudgetFixture().all().all { it is BudgetRead.Ready })
        }
    }
    @Test fun failuresRemainFailuresAndMayBeRetriedWithoutLeakingNodeText() {
        for (status in listOf(302, 401, 429, 500, 503)) {
            val f = BudgetFixture(); f.status = status; f.body = "private node text"
            val reason = if (status in listOf(302, 401)) Failure.NOT_ADMITTED else Failure.REJECTED
            assertEquals(List(3) { BudgetRead.Failed(reason) }, f.all())
            f.status = 200; f.body = null
            assertTrue(f.all().all { it is BudgetRead.Ready })
        }
        val f = BudgetFixture(); f.offline = true
        assertEquals(List(3) { BudgetRead.Failed(Failure.TRANSPORT) }, f.all())
    }
}
