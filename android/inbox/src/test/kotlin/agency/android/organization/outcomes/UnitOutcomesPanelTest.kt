package agency.android.organization.outcomes

import agency.android.client.node.Failure
import agency.android.client.organization.*
import agency.android.client.organization.outcomes.KpiSeries
import agency.android.client.organization.outcomes.OutcomesRead
import agency.android.client.reading.Reading
import agency.android.client.organization.outcomes.Uncounted
import agency.android.inbox.InboxTheme
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.unit.dp
import java.text.Normalizer
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** The Results tab draws what the node gave for the org's KPIs and nothing it was not given: no number of its own, and no 0 for a day with none. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class UnitOutcomesPanelTest {
    @get:Rule val compose = createComposeRule()
    private var retried = 0
    // A unit with a target for each of the sample KPIs, so that each has its card.
    private val kpis = listOf("revenue", "activation", "lead-time", "balance").map { ChartKpi(it, it, KpiUnit.COUNT, null) }
    private fun chartWith(targeted: List<ChartKpi>, known: List<ChartKpi> = kpis) = OrganizationChart("acme", "Acme", 1, 2, null, null,
        listOf(ChartUnit("app", "App", null, null, null, ChartHolds(0, 0), null, null, targeted.map { ChartTarget(it.id, "45", "2027-01-31") })),
        emptyList(), known)
    private fun show(reading: OutcomesReading, chart: OrganizationChart = chartWith(kpis)) =
        compose.setContent { InboxTheme { UnitOutcomesPanel(chart, "app", reading) { retried++ } } }
    private fun ready(vararg series: KpiSeries) =
        Reading.Complete(OutcomesRead.Ready(outcomes(*series))) as OutcomesReading
    private fun textOf(tag: String) = Normalizer.normalize(
        compose.onNodeWithTag(tag).fetchSemanticsNode().config.getOrNull(SemanticsProperties.Text)?.joinToString("") { it.text }.orEmpty(),
        Normalizer.Form.NFKC)

    @Test fun eachKpiSaysWhichWayIsBetterItsLatestNumberAndItsDay() {
        show(ready(*sampleSeries))
        compose.onNodeWithText("KPIs").assertExists()
        compose.onNodeWithText("These numbers are for the whole org. Numbers for individual units are not available yet.").assertExists()
        assertEquals("¥1,350,000", textOf("outcome-value-revenue"))
        compose.onNodeWithText("Last number entered: Nov 20").assertExists()
        assertEquals("41.5%", textOf("outcome-value-activation"))
        compose.onNodeWithText("Last number entered: Nov 24").assertExists()
        compose.onAllNodesWithText("Higher is better.").assertCountEquals(2)
        compose.onNodeWithText("Lower is better.").assertExists()
    }

    @Test fun aKpiWhosePluginCannotBeReadSaysSoAndKeepsItsNumber() {
        show(ready(*sampleSeries.mapIndexed { at, one -> if (at == 0) one.copy(unread = true) else one }.toTypedArray()))
        compose.onAllNodesWithText("Plugin: Cannot be read").assertCountEquals(1)
        assertEquals("¥1,350,000", textOf("outcome-value-revenue"))
    }

    @Test fun aKpiWhosePluginHasNoNumberToGiveSaysWhy() {
        val first = sampleSeries.first()
        show(ready(*Uncounted.entries.mapIndexed { at, why -> first.copy(kpi = first.kpi.copy(id = kpis[at].id), uncounted = why) }.toTypedArray()))
        for (words in listOf("Nothing to count", "Counted on another node", "Its unit has no team or repository to count",
            "Not counted, the repository is shared")) compose.onAllNodesWithText("Plugin: $words").assertCountEquals(1)
    }

    @Test fun aNumberIsReadAsMovedFromItsBaselineAndCalledBetterOrWorse() {
        show(ready(*sampleSeries))
        assertEquals("rose +¥150,000 since Oct 31 (¥1,200,000).", textOf("outcome-move-revenue").removeSuffix(" better"))
        assertTrue(textOf("outcome-move-revenue").endsWith("better"))
        assertTrue(textOf("outcome-move-activation").startsWith("fell −3.5 points since Nov 10 (45%)."))
        assertTrue(textOf("outcome-move-activation").endsWith("worse"))
    }

    // The word says the direction, so the change has no sign, and no space stands beside a particle.
    @Test @Config(qualifiers = "ja-w390dp-h844dp") fun theMovementIsOneJapaneseSentence() {
        show(ready(*sampleSeries))
        assertEquals("10月31日の¥1,200,000から¥150,000上がった。 良\u2060い\u2060方", textOf("outcome-move-revenue"))
        assertEquals("11月10日の45%から3.5ポイント下がった。 悪\u2060い\u2060方", textOf("outcome-move-activation"))
    }

    // The good-or-bad word moves to the next line whole, wherever the width makes the line run out.
    @Test @GraphicsMode(GraphicsMode.Mode.NATIVE) @Config(qualifiers = "ja-w390dp-h844dp") fun theGoodOrBadWordIsNeverSplitBetweenTwoLines() {
        var width by mutableIntStateOf(390)
        compose.setContent { InboxTheme { Box(Modifier.width(width.dp)) { UnitOutcomesPanel(chartWith(kpis), "app", ready(*sampleSeries)) {} } } }
        for (next in 390 downTo 200) {
            width = next
            compose.waitForIdle()
            listOf("revenue" to "良い方", "activation" to "悪い方").forEach { (kpi, word) ->
                val layouts = mutableListOf<TextLayoutResult>()
                compose.onNodeWithTag("outcome-move-$kpi").performSemanticsAction(SemanticsActions.GetTextLayoutResult) { it(layouts) }
                val layout = layouts.single()
                val shown = layout.layoutInput.text.text
                assertEquals("$word at $next dp", layout.getLineForOffset(shown.indexOf(word.first())), layout.getLineForOffset(shown.indexOf(word.last())))
            }
        }
    }

    @Test fun aKpiWithNoNumberAndNoBaselineSaysSoAndDrawsNothingForIt() {
        show(ready(*sampleSeries))
        compose.onNodeWithText("No number has been entered yet.").assertExists()
        compose.onNodeWithTag("outcome-value-lead-time").assertDoesNotExist()
        compose.onNodeWithTag("outcome-move-lead-time").assertDoesNotExist()
        compose.onNodeWithTag("outcome-trend-lead-time").assertDoesNotExist()
    }

    @Test fun aKpiWithOnlyABaselineGivesItsLastNumberInTheWordsOfAPeriodWithNone() {
        show(ready(KpiSeries(revenue, emptyList(), day("2026-10-31", 1_200_000.0))))
        compose.onNodeWithText("No number in this period.").assertExists()
        compose.onNodeWithText("Last number: ¥1,200,000, Oct 31.", substring = true).assertExists()
        compose.onNodeWithTag("outcome-value-revenue").assertDoesNotExist()
    }

    @Test fun aKpiWithNoGoodWaySaysNothingOfBetterOrWorse() {
        show(ready(KpiSeries(balance.copy(), listOf(day("2026-11-21", 100.0)), day("2026-11-10", 50.0))))
        compose.onNodeWithText("Higher is better.").assertDoesNotExist()
        compose.onNodeWithText("Lower is better.").assertDoesNotExist()
        assertTrue(textOf("outcome-move-balance").startsWith("rose +$50.00 since Nov 10 ($50.00)."))
        assertTrue(!textOf("outcome-move-balance").endsWith("better") && !textOf("outcome-move-balance").endsWith("worse"))
    }

    @Test fun aNumberThatDidNotMoveSaysUnchangedAndIsNotCalledBetterOrWorse() {
        show(ready(KpiSeries(activation, listOf(day("2026-11-24", 45.0)), day("2026-11-10", 45.0))))
        compose.onNodeWithText("Unchanged since Nov 10 (45%).").assertExists()
        compose.onNodeWithText("better").assertDoesNotExist()
        compose.onNodeWithText("worse").assertDoesNotExist()
    }

    @Test fun aKpiWithANegativeNumberListsItsNumbersInPlaceOfTheChart() {
        show(ready(*sampleSeries))
        compose.onNodeWithTag("outcome-list-balance").assertExists()
        compose.onNodeWithTag("outcome-trend-balance").assertDoesNotExist()
        // The latest number, and the same number among the listed ones.
        compose.onAllNodesWithText("-$300.50").assertCountEquals(2)
        compose.onNodeWithText("$1,200.00").assertExists()
        compose.onNodeWithTag("outcome-trend-activation").assertExists()
    }

    @Test fun touchingTheChartSaysTheNumberOfThatDayAndNoNumberWhereThereIsNone() {
        show(ready(KpiSeries(activation, listOf(day("2026-11-17", 43.2), day("2026-11-24", 41.5)), null)))
        compose.onNodeWithTag("outcome-picked-activation").assertDoesNotExist()
        compose.onNodeWithContentDescription("Activation, over the period").performTouchInput { down(Offset(width - 2f, height / 2f)); up() }
        compose.onNodeWithTag("outcome-picked-activation").assertTextEquals("Nov 24: 41.5%")
        compose.onNodeWithContentDescription("Activation, over the period").performTouchInput { down(Offset(2f, height / 2f)); up() }
        compose.onNodeWithTag("outcome-picked-activation").assertTextEquals("Nov 11: No number")
    }

    @Test fun anOrgWithNoKpisSaysSoAndLoadingDrawsNoNumber() {
        show(ready())
        compose.onNodeWithTag("outcomes-empty").assertExists()
        compose.onNodeWithText("This unit has no results yet").assertExists()
        compose.onNodeWithText("KPIs").assertDoesNotExist()
    }

    @Test fun whileTheNodeHasNotAnsweredThePanelHasBarsAndNoNumber() {
        show(Reading.Loading)
        compose.onNodeWithTag("outcomes-loading").assertExists()
        compose.onNodeWithText("KPIs").assertExists()
        compose.onNodeWithTag("outcome-value-revenue").assertDoesNotExist()
    }

    @Test fun onlyTheKpisTheUnitHasATargetForHaveACardWhichSaysTheTarget() {
        show(ready(*sampleSeries), chartWith(kpis.filter { it.id == "activation" }))
        compose.onNodeWithTag("outcome-target-activation").assertTextEquals("Target 45, by Jan 31, 2027")
        compose.onNodeWithTag("outcome-activation").assertExists()
        compose.onNodeWithTag("outcome-revenue").assertDoesNotExist()
        compose.onNodeWithTag("outcomes-no-target").assertDoesNotExist()
    }

    @Test fun aUnitWithNoTargetSaysSoWithoutWaitingForTheNumbers() {
        show(Reading.Loading, chartWith(emptyList()))
        compose.onNodeWithText("This unit has no target yet").assertExists()
        compose.onNodeWithTag("outcomes-loading").assertDoesNotExist()
        compose.onNodeWithText("KPIs").assertDoesNotExist()
    }

    @Test fun anOrgWithNoKpiIsNotToldToSetATarget() {
        show(Reading.Loading, chartWith(emptyList(), known = emptyList()))
        compose.onNodeWithTag("outcomes-empty").assertExists()
        compose.onNodeWithTag("outcomes-no-target").assertDoesNotExist()
    }

    @Test fun aFailedReadSaysSoAndCanBeReadAgainWithNoNodeText() {
        show(Reading.Complete(OutcomesRead.Failed(Failure.REJECTED)))
        compose.onNodeWithText("This page could not be loaded.").assertExists()
        compose.onNodeWithTag("outcomes-retry").performClick()
        assertEquals(1, retried)
    }
}
