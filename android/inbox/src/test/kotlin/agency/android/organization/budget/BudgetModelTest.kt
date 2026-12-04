package agency.android.organization.budget

import agency.android.client.organization.*
import agency.android.client.organization.budget.*
import agency.android.client.node.*
import org.junit.Assert.*
import org.junit.Test

/** Criteria for #2285: only compatible, complete team readings may enter a sum. */
class BudgetModelTest {
    @Test fun partialAndFailedTeamsNeverBecomeACompleteZero() {
        val readings = listOf(team("app", 12.5), team("site", 0.0, partial = true),
            TeamSpend(unit("lost", "root"), BudgetRead.Failed(Failure.TRANSPORT)))
        val spend = spendOf(readings)
        assertEquals(12.5, spend.amount!!, 0.0); assertEquals(listOf("site", "lost"), spend.unread.map { it.id })
        assertNull(spendOf(readings.drop(1)).amount)
        assertNull(spendOf(emptyList()).amount)
    }
    @Test fun differentWeeksCannotBeAddedAndZeroIsStillKnown() {
        val mixed = spendOf(listOf(team("app", 12.5), team("site", 4.0, week = "2026-11-30")))
        assertNull(mixed.amount); assertEquals(listOf("app", "site"), mixed.differentWeeks.map { it.id })
        assertEquals(0.0, spendOf(listOf(team("app", 0.0))).amount!!, 0.0)
    }
    @Test fun childAllocationUsesNodeGivenAndDistinguishesUnsetFromZero() {
        val answer = budgets(cap = 50, given = 60, exceeded = true)
        val split = allocationOf(chart(), "root", answer)
        assertEquals(60.0, split.end, 0.0); assertEquals(60L, split.given)
        assertNull(split.rows[0].budget.amount.cap); assertEquals(0L, split.rows[1].budget.amount.cap)
        assertTrue(split.budget.exceeded)
        val noFrame = allocationOf(chart(), "root", budgets(cap = null, given = null))
        assertNull(noFrame.budget.amount.cap); assertEquals(0L, noFrame.given)
        val capped = allocationOf(chart(), "root", budgets(cap = 100, given = 60))
        assertEquals(100.0, capped.end, 0.0)
    }
    @Test fun missingRowsFailAndSubtreeDoesNotReadSiblingsOrLoop() {
        try { allocationOf(chart(), "root", budgets().copy(units = emptyList())); fail("missing row") }
        catch (failure: NodeFailure) { assertEquals(Failure.INVALID_RESPONSE, failure.reason) }
        val readings = listOf(team("root", 3.0), team("app", 10.0), team("site", 5.0), team("outside", 1000.0))
        val rows = breakdownOf(chart(), "root", readings)
        assertEquals(listOf("root", "app", "site"), rows.map { it.unit.id })
        assertEquals(listOf(3.0, 10.0, 5.0), rows.map { it.spend.amount })
        assertTrue(rows.first().self)
    }
    @Test fun remoteSourceWithSameIdNeverUsesHomeThreshold() {
        val source = FundingSource("one", "Source", "subscription", emptyList(), listOf(SameSource("https://peer.example.test", "one")))
        val home = FundingNode("https://home.example.test", "Home", true, FundingReading.Read(listOf(source)))
        val peer = home.copy(origin = "https://peer.example.test", label = "Peer", isHome = false,
            reading = FundingReading.Read(listOf(source.copy(label = "Other"))))
        val funding = BudgetFunding(listOf(home, peer), mapOf("one" to 80))
        assertEquals(80, thresholdOf(funding, home, "one")); assertNull(thresholdOf(funding, peer, "one"))
        assertEquals(listOf("Other" to "Peer"), sameAsOf(funding, source))
    }
}
internal fun unit(id: String, parent: String? = null) = ChartUnit(id, id, parent, null, ChartTeam("https://home.example.test"), ChartHolds(0, 0), null, null)
internal fun chart() = OrganizationChart("acme", "Acme", 1, 2, null, "owner",
    listOf(unit("root"), unit("app", "root"), unit("site", "root"), unit("outside")), emptyList())
internal fun amount(cap: Long? = null, spent: Double = 12.5, partial: Boolean = false) =
    BudgetAmount(spent, cap, cap?.let { "ok" }, partial)
internal fun budgets(cap: Long? = 50, given: Long? = 20, exceeded: Boolean = false) =
    UnitBudgets("acme", "2026-11-23", amount(cap), listOf(UnitBudget("root", amount(cap), given, exceeded),
        UnitBudget("app", amount(), null, false), UnitBudget("site", amount(0), null, false)))
internal fun team(id: String, spent: Double, partial: Boolean = false, week: String = "2026-11-23") =
    TeamSpend(unit(id), BudgetRead.Ready(TeamBudget(week, amount(spent = spent, partial = partial))))
