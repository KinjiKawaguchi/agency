package agency.android.client.held

import agency.android.client.node.Failure
import agency.android.client.organization.*
import agency.android.client.organization.budget.*
import org.junit.Assert.*
import org.junit.Test

/** The names and present values a held change refers to are read for the orgs that hold a change that needs them, and a read that does not come is left out. */
class HeldNamesTest {
    private val chart = OrganizationChart("acme", "Acme", 1, 2, null, null,
        listOf(ChartUnit("web", "Web", null, null, null, ChartHolds(0, 0), null, null, listOf(ChartTarget("signups", "300", "2026-12-01")))), emptyList(),
        listOf(ChartKpi("signups", "Sign-ups", KpiUnit.COUNT, null)))

    private class Organizations(val chart: ChartRead, val budgets: BudgetRead<UnitBudgets>) : agency.android.client.organization.Organizations {
        val asked = mutableListOf<String>()
        override val account = "alice"
        override val isGuest = false
        override val organizations = listOf(OrganizationRef("acme", "Acme", true))
        override fun chart(org: String): ChartRead { asked += "chart $org"; return chart }
        override val unitPage = UnitPageReads(states = object : agency.android.client.organization.state.UnitStates {
            override fun view(org: String, team: String) = agency.android.client.organization.state.UnitRead.Denied
            override fun activity(org: String, team: String, since: String) = agency.android.client.organization.state.UnitRead.Denied
        }, budgets = object : BudgetReads {
            override fun team(org: String, team: String): BudgetRead<TeamBudget> = BudgetRead.Denied
            override fun units(org: String): BudgetRead<UnitBudgets> { asked += "budgets $org"; return budgets }
        })
    }

    private fun budgets() = BudgetRead.Ready(UnitBudgets("acme", "2026-12-07", "2026-12-10T00:00:00Z", UnitBudget(null, 0.0, null, null, false, null, false),
        listOf(UnitBudget("web", 1.5, 300, BudgetState.OK, false, null, false))))
    private fun change(kind: String) = HeldFields(kind, "acme", "words", unit = "web", kpi = "signups")

    @Test fun theNamesTheTargetsAndTheBudgetsAreReadForAnOrgThatHoldsAChangeThatNeedsThem() {
        val orgs = Organizations(ChartRead.Ready(chart), budgets())
        val names = HeldNames.read(orgs, listOf(change("setTarget")))
        assertEquals(listOf("chart acme", "budgets acme"), orgs.asked)
        assertEquals("Web", names.unit("acme", "web"))
        assertEquals("Sign-ups", names.kpi("acme", "signups"))
        assertEquals(HeldTarget("300", "2026-12-01"), names.target("acme", "web", "signups"))
        assertEquals(300L, names.budget("acme", "web"))
        assertNull("the same id is another thing in another org", names.unit("lab", "web"))
    }

    @Test fun nothingIsReadForAChangeThatNamesNoOneOrForAnOrgThatHoldsNone() {
        val orgs = Organizations(ChartRead.Ready(chart), budgets())
        assertEquals(HeldNames.NONE, HeldNames.read(orgs, listOf(change("addMember"), change("rotateMoon"), HeldFields(null, "acme", null))))
        assertEquals(HeldNames.NONE, HeldNames.read(orgs, listOf(change("setTarget").copy(org = "other")).filter { it.org == "none" }))
        assertTrue(orgs.asked.isEmpty())
    }

    @Test fun aReadThatDoesNotComeLeavesWhatItWouldHaveNamedToItsId() {
        val noChart = HeldNames.read(Organizations(ChartRead.Failed(Failure.TRANSPORT), budgets()), listOf(change("setUnitBudget")))
        assertNull(noChart.unit("acme", "web"))
        assertEquals(300L, noChart.budget("acme", "web"))
        val noBudgets = HeldNames.read(Organizations(ChartRead.Ready(chart), BudgetRead.Failed(Failure.TRANSPORT)), listOf(change("setUnitBudget")))
        assertEquals("Web", noBudgets.unit("acme", "web"))
        assertNull(noBudgets.budget("acme", "web"))
        assertNull(HeldNames.read(Organizations(ChartRead.Denied, BudgetRead.Denied), listOf(change("setTarget"))).unit("acme", "web"))
    }

    @Test fun theKindsThatNeedNamesAreTheOnesBeyondTheFourThatNameAMemberOrADevice() {
        for (kind in listOf("setAim", "clearAim", "setTarget", "clearTarget", "setUnitBudget", "clearUnitBudget", "setTalkCustody", "unitChange")) assertTrue(kind, HeldNames.needsNames(kind))
        for (kind in listOf("addMember", "addDevice", "removeDevice", "renameDevice", "claimSeat", "rotateMoon", null)) assertFalse(kind.toString(), HeldNames.needsNames(kind))
    }
}
