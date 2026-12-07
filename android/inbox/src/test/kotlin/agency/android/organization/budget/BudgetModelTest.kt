package agency.android.organization.budget

import agency.android.client.node.Failure
import agency.android.client.organization.budget.*
import agency.android.client.reading.Reading
import java.util.Locale
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** Criteria for #2285: what the tab adds up and leaves out, before any of it is drawn. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class BudgetModelTest {
    private val chart = budgetChart()
    private fun team(id: String) = chart.units.first { it.id == id }
    private fun readings(vararg pairs: Pair<String, TeamBudget?>) = pairs.map { (id, answer) -> TeamReading(team(id), answer) }

    @Test fun aPartialOrUnreadTeamIsNamedAndNeverAddedAsZero() {
        val spend = spendOf(readings("product" to teamBudget(10.0), "app" to teamBudget(0.0, partial = true), "web" to null, "studio" to teamBudget(5.5)))
        assertEquals(15.5, spend.amount!!, 0.0)
        assertEquals(listOf("app", "web"), spend.unread.map { it.id })
        assertEquals("2026-11-30", spend.weekStart)
        val none = spendOf(readings("app" to null, "web" to teamBudget(3.0, partial = true)))
        assertNull(none.amount); assertNull(none.weekStart); assertNull(none.differentWeeks)
        // A sum past what a number holds is no amount, and every team it would have added is named.
        val huge = spendOf(readings("app" to teamBudget(Double.MAX_VALUE), "web" to teamBudget(Double.MAX_VALUE)))
        assertNull(huge.amount)
        assertEquals(listOf("app", "web"), huge.unread.map { it.id })
    }

    @Test fun answersForDifferentWeeksAreNotAddedAndOnlyTheTeamsOffTheSharedWeekAreNamed() {
        val tie = spendOf(readings("product" to teamBudget(10.0), "app" to teamBudget(4.0, "2026-12-07"), "web" to null))
        assertNull(tie.amount)
        assertEquals(listOf("product", "app"), tie.differentWeeks!!.map { it.id })
        assertEquals(listOf("web"), tie.unread.map { it.id })
        fun named(vararg weeks: String) = spendOf(readings(*listOf("product", "app", "web").zip(weeks.toList())
            .map { (id, week) -> id to teamBudget(10.0, week) }.toTypedArray())).let { it.amount to it.differentWeeks?.map { unit -> unit.id } }
        assertEquals(null to listOf("web"), named("2026-11-30", "2026-11-30", "2026-12-07"))
        assertEquals(null to listOf("product"), named("2026-12-07", "2026-11-30", "2026-11-30"))
        assertEquals(null to listOf("product", "app", "web"), named("2026-11-23", "2026-11-30", "2026-12-07"))
        assertEquals(30.0 to null, named("2026-11-30", "2026-11-30", "2026-11-30"))
    }

    @Test fun theBreakdownIsEachChildsSubtreeAndTheUnitOnlyWhenItsOwnTeamSpent() {
        val all = readings("product" to teamBudget(10.0), "app" to teamBudget(4.0), "web" to null, "studio" to teamBudget(6.0))
        val rows = breakdownOf(chart, "product", all)
        assertEquals(listOf("product" to true, "dev" to false, "studio" to false), rows.map { it.unit.id to it.self })
        assertEquals(4.0, rows[1].spend.amount!!, 0.0)
        assertEquals(listOf("web"), rows[1].spend.unread.map { it.id })
        val idle = breakdownOf(chart, "product", readings("product" to teamBudget(0.0), "app" to teamBudget(4.0)))
        assertEquals(listOf("dev", "studio"), idle.map { it.unit.id })
        assertEquals(emptyList<BreakdownRow>(), breakdownOf(chart, "app", readings("app" to teamBudget(4.0))))
    }

    @Test fun theAllocationIsTheNodesAmountsInTheChartsChildrenAndAMissingRowIsNoAllocation() {
        val split = allocationOf(chart, "dev", sampleBudgets())!!
        assertEquals(listOf("app", "web"), split.rows.map { it.first.id })
        assertEquals(600L to 600L, split.given to split.end)
        assertEquals(1000L, allocationOf(chart, "product", sampleBudgets())!!.end)
        val nothingGiven = allocationOf(chart, "dev", unitBudgets(row("dev", 1.0), row("app", 1.0), row("web", 1.0)))!!
        assertEquals(0L to 0L, nothingGiven.given to nothingGiven.end)
        assertNull(allocationOf(chart, "dev", unitBudgets(row("dev", 1.0), row("app", 1.0))))
        assertNull(allocationOf(chart, "dev", unitBudgets(row("app", 1.0), row("web", 1.0))))
    }

    @Test fun oneRefusedTeamRefusesTheSpendAndOtherwiseEachTeamIsItsOwn() {
        val product = team("product"); val app = team("app")
        assertEquals(Reading.Complete(TeamSpend.Refused),
            spendReadingOf(listOf(product to BudgetRead.Ready(teamBudget(1.0)), app to BudgetRead.Denied)))
        val partial = spendReadingOf(listOf(product to BudgetRead.Failed(Failure.REJECTED), app to BudgetRead.Ready(teamBudget(2.0))))
        assertTrue(partial is Reading.Partial)
        assertEquals(listOf(TeamReading(product, null), TeamReading(app, teamBudget(2.0))), teamReadingsOf(partial, listOf(product, app)))
        val failed = spendReadingOf(listOf(product to BudgetRead.Failed(Failure.TRANSPORT)))
        assertTrue(failed is Reading.Unreadable)
        assertNull(teamReadingsOf(failed, listOf(product)))
        assertNull(teamReadingsOf(Reading.Loading, listOf(product)))
    }

    @Test fun theTabIsHiddenOnlyWhenTheNodeRefusesEveryPartItWouldShow() {
        val refused = Reading.Complete(TeamSpend.Refused)
        val denied = Reading.Complete(BudgetRead.Denied)
        assertTrue(budgetTabShown(chart, "product", BudgetReadings(Reading.Loading, Reading.Loading)))
        assertTrue(budgetTabShown(chart, "product", BudgetReadings(refused, Reading.Loading)))
        assertTrue(budgetTabShown(chart, "product", BudgetReadings(Reading.Unreadable(emptyList()), denied)))
        assertFalse(budgetTabShown(chart, "product", BudgetReadings(refused, denied)))
        // A unit with nothing below it has no allocation to show, so the units' read alone does not keep the tab.
        assertFalse(budgetTabShown(chart, "app", BudgetReadings(refused, Reading.Complete(BudgetRead.Ready(sampleBudgets())))))
    }

    @Test fun theFormatsAreTheWebs() {
        val en = BudgetFormat(Locale.ENGLISH); val ja = BudgetFormat(Locale.JAPANESE)
        assertEquals("$1,234.5" to "$1,235", en.money(1234.5) to en.wholeMoney(1234.5))
        assertEquals("$1,000,000", ja.money(1_000_000L))
        assertEquals("80%" to "34%", en.percent(79.5) to en.percent(34.4))
        assertEquals("Nov 30" to "11月30日", en.day("2026-11-30") to ja.day("2026-11-30"))
        assertEquals("App, Web and Studio", en.names(listOf("App", "Web", "Studio")))
        assertEquals("App、Web、Studio", ja.names(listOf("App", "Web", "Studio")))
    }
}
