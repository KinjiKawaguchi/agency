package agency.android.organization.budget

import agency.android.client.organization.budget.*
import java.time.Instant
import java.time.ZoneOffset
import java.util.Locale
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** Criteria for #2836: which nodes a unit's tab shows, and the pace facts, as the web works them out. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class FundingModelTest {
    private val funding = sampleFunding()
    private fun window(utilization: Int, forecast: WindowForecast?, resetsAt: String = "2026-11-27T14:20:00Z") =
        UsageWindow(WindowName.SEVEN_DAY, utilization, resetsAt, forecast)
    private fun pace(projected: Int, hasPace: Boolean? = true, fullAt: String? = null) = WindowForecast(projected, ForecastStatus.ON_PACE, fullAt, hasPace)

    @Test fun theUnitsNodesAreTheOnesItsTeamsRunOnInTheNodesOrder() {
        assertEquals(listOf("home", "bob", "carol", "dave", "erin"), nodesFor(funding, teams("product")).map { it.label })
        assertEquals(listOf("bob", "carol"), nodesFor(funding, teams("dev")).map { it.label })
        assertEquals(emptyList<NodeFunding>(), nodesFor(funding, emptyList()))
        assertEquals("https://erin.example" to "http://erin.example:8080", originOf("https://ERIN.example:443/x") to originOf("http://erin.example:8080"))
        assertEquals("not a url", originOf("not a url"))
    }

    @Test fun onlyTheHomeNodesSourcesHaveALineToWatch() {
        val (home, bob) = funding.nodes
        assertEquals(80, thresholdOf(funding, home, "max"))
        assertNull(thresholdOf(funding, bob, "team-max"))
        assertNull(thresholdOf(funding, home, "key"))
    }

    @Test fun theSameAccountIsNamedByTheNodesLabelsOrElseTheIdsGiven() {
        val max = (funding.nodes[0].state as NodeFundingState.Read).sources[0]
        assertEquals(listOf(SameSubscription("bob", "Team Max")), sameAsOf(funding, max))
        val unknown = max.copy(sameAs = listOf(SameSource("https://gone.example", "s1"), SameSource("https://carol.example", "s2")))
        assertEquals(listOf(SameSubscription("https://gone.example", "s1"), SameSubscription("carol", "s2")), sameAsOf(funding, unknown))
    }

    @Test fun theLineIsReachedOnTheStraightPaceOnlyWhenTheNodeGaveAPaceThatGetsThere() {
        assertEquals(Instant.parse("2026-11-25T15:11:36.774Z"), reachesAt(window(62, pace(91)), 80, FUNDING_NOW))
        assertNull(reachesAt(window(62, pace(79)), 80, FUNDING_NOW))
        assertNull(reachesAt(window(62, pace(91, hasPace = null)), 80, FUNDING_NOW))
        assertNull(reachesAt(window(62, null), 80, FUNDING_NOW))
        assertNull(reachesAt(window(80, pace(91)), 80, FUNDING_NOW))
    }

    @Test fun eachPaceFactIsTheWebsAndAFullWindowSaysNone() {
        assertEquals(Pace.Over(80), paceOf(window(81, pace(120)), 80, FUNDING_NOW))
        assertEquals(Pace.Reaches(80, Instant.parse("2026-11-25T15:11:36.774Z")), paceOf(window(62, pace(91)), 80, FUNDING_NOW))
        assertEquals(Pace.Full("2026-11-26T09:00:00Z"), paceOf(window(62, pace(130, fullAt = "2026-11-26T09:00:00Z")), null, FUNDING_NOW))
        assertEquals(Pace.Expected(91), paceOf(window(62, pace(91)), null, FUNDING_NOW))
        assertEquals(Pace.NoPace, paceOf(window(62, pace(0, hasPace = false)), null, FUNDING_NOW))
        assertNull(paceOf(window(62, pace(91, hasPace = null)), null, FUNDING_NOW))
        assertNull(paceOf(window(62, null), null, FUNDING_NOW))
        assertNull(paceOf(window(100, pace(130, fullAt = "2026-11-26T09:00:00Z")), null, FUNDING_NOW))
    }

    @Test fun aReadingFromBeforeTheResetIsReset() {
        assertTrue(isReset(window(10, null, "2026-11-24T12:00:00Z"), FUNDING_NOW))
        assertFalse(isReset(window(10, null, "2026-11-24T12:00:01Z"), FUNDING_NOW))
    }

    @Test fun theTabStaysForTheFundingAlone() {
        val chart = budgetChart()
        val refused = agency.android.client.reading.Reading.Complete(TeamSpend.Refused)
        val denied = agency.android.client.reading.Reading.Complete(BudgetRead.Denied)
        assertTrue(budgetTabShown(chart, "app", BudgetReadings(refused, denied, agency.android.client.reading.Reading.Loading)))
        assertFalse(budgetTabShown(chart, "app", BudgetReadings(refused, denied, denied)))
    }

    @Test fun timesAreTheWebsDateTimeAndTimeLeft() {
        val en = BudgetFormat(Locale.ENGLISH, ZoneOffset.UTC); val ja = BudgetFormat(Locale.JAPANESE, ZoneOffset.UTC)
        assertEquals("Nov 25, 3:11 PM", en.dateTime(Instant.parse("2026-11-25T15:11:36Z")))
        assertEquals("11月25日 15:11", ja.dateTime(Instant.parse("2026-11-25T15:11:36Z")))
        assertEquals("3 days 2 hours", en.remaining(Instant.parse("2026-11-27T14:20:00Z"), FUNDING_NOW))
        assertEquals("40 minutes", en.remaining(Instant.parse("2026-11-24T12:40:30Z"), FUNDING_NOW))
        assertEquals("1 minute" to "0 minutes", en.remaining(Instant.parse("2026-11-24T12:00:20Z"), FUNDING_NOW) to en.remaining(FUNDING_NOW, FUNDING_NOW))
        assertEquals("3 日 2 時間", ja.remaining(Instant.parse("2026-11-27T14:20:00Z"), FUNDING_NOW))
    }

    private fun teams(unit: String) = agency.android.organization.teamsUnder(fundingChart(), unit)
}
