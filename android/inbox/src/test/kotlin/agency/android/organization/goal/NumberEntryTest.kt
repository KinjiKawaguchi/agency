package agency.android.organization.goal

import agency.android.client.node.Failure
import agency.android.client.organization.ChartTarget
import agency.android.client.organization.KpiUnit
import agency.android.client.organization.OrganizationChart
import agency.android.client.organization.outcomes.*
import agency.android.client.reading.Reading
import agency.android.inbox.InboxTheme
import agency.android.organization.OrganizationWords
import agency.android.organization.goal.numbers.HistoryContent
import agency.android.organization.goal.numbers.rememberNumberControls
import agency.android.organization.outcomes.OutcomeFormat
import agency.android.organization.outcomes.OutcomeUi
import agency.android.organization.outcomes.OutcomesReading
import agency.android.organization.outcomes.outcomes
import agency.android.organization.outcomes.sampleSeries
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import java.math.BigDecimal
import java.time.LocalDate
import java.util.Locale
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.CountDownLatch
import java.util.concurrent.atomic.AtomicInteger
import kotlinx.coroutines.Dispatchers
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/**
 * The owner enters a number of a KPI under its card, and lists the numbers entered. They are the owner's alone (the numbers' own reading is what says so), one entry is under way at a time,
 * and what is said afterwards is what the node answered: the entry as it has it, its refusal, or that it is not known whether the entry took effect.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h3000dp")
class NumberEntryTest {
    @get:Rule val compose = createComposeRule()
    private val ended = AtomicInteger()
    private val KPI = OutcomeKpi("revenue", "Revenue", KpiUnit.MONEY, "JPY", GoodWhen.HIGHER)

    private fun ready(vararg series: KpiSeries) = Reading.Complete(OutcomesRead.Ready(outcomes(*series))) as OutcomesReading
    private fun show(fake: FakeNumbers?, reading: OutcomesReading? = ready(*sampleSeries), chart: OrganizationChart = goalChart()) = compose.setContent {
        InboxTheme {
            val controls = rememberNumberControls(fake, "acme", Dispatchers.IO) { ended.incrementAndGet() }
            UnitGoalPanel(chart, "product", null, reading, controls)
        }
    }
    private fun enter(kpi: String, text: String) {
        compose.onNodeWithTag("enter-open-$kpi").performClick()
        compose.onNodeWithTag("enter-value-$kpi").performTextInput(text)
    }
    private fun save(kpi: String) = compose.onNodeWithTag("enter-save-$kpi").performClick()
    private fun exists(tag: String) = compose.onAllNodesWithTag(tag).fetchSemanticsNodes().isNotEmpty()
    private fun waitFor(tag: String) = compose.waitUntil(5_000) { exists(tag) }
    private fun typed(tag: String) = compose.onNodeWithTag(tag).fetchSemanticsNode().config[SemanticsProperties.EditableText].text

    @Test fun theButtonsAreOnlyThereForTheOwnersNumbersOfTheKpi() {
        show(FakeNumbers())
        for (kpi in listOf("revenue", "activation")) {
            compose.onNodeWithTag("enter-open-$kpi").assertExists()
            compose.onNodeWithTag("history-toggle-$kpi").assertExists()
        }
        compose.onNodeWithTag("enter-open-response").assertDoesNotExist()
    }

    @Test fun noButtonsWithoutTheControls() {
        show(null)
        compose.onNodeWithTag("enter-open-revenue").assertDoesNotExist()
        compose.onNodeWithTag("history-toggle-revenue").assertDoesNotExist()
    }

    @Test fun noButtonsWhileTheNumbersAreRead() {
        show(FakeNumbers(), Reading.Loading)
        compose.onNodeWithTag("enter-open-revenue").assertDoesNotExist()
    }

    @Test fun noButtonsWhenTheNodeRefusesTheNumbers() {
        show(FakeNumbers(), Reading.Complete(OutcomesRead.Denied))
        compose.onNodeWithTag("enter-open-revenue").assertDoesNotExist()
    }

    @Test fun noButtonsWhenTheNumbersCouldNotBeRead() {
        show(FakeNumbers(), Reading.Complete(OutcomesRead.Failed(Failure.TRANSPORT)))
        compose.onNodeWithTag("enter-open-revenue").assertDoesNotExist()
    }

    @Test fun theFormOpensWithTheNodesTodayAndSendsTheKpiTheDayAndTheNumber() {
        val fake = FakeNumbers(); show(fake)
        enter("activation", "41.50")
        compose.onNodeWithTag("enter-day-activation").assertTextContains("Nov 24", substring = true)
        save("activation")
        waitFor("enter-result-activation")
        assertEquals(listOf(NumberInput("activation", LocalDate.of(2026, 11, 24), BigDecimal("41.50"))), fake.entered.toList())
        compose.onNodeWithTag("enter-result-activation").assertTextEquals("Saved 41.5% for Nov 24.")
        compose.waitUntil(5_000) { typed("enter-value-activation").isEmpty() }
        assertEquals("the page reads the numbers again", 1, ended.get())
    }

    private val secondsChart = OrganizationChart("acme", "Acme", 1, 2, null, null, listOf(unit("product", "Product", null, ChartTarget("response", "172800", "2027-03-31"))), emptyList(), listOf(revenue, activation, response))
    private val answerSeries = KpiSeries(OutcomeKpi("response", "Time to answer", KpiUnit.SECONDS, null, GoodWhen.LOWER), emptyList(), null)

    @Test fun aNumberOfAKpiInSecondsIsTypedAsADurationAndSentAsSeconds() {
        val fake = FakeNumbers(); show(fake, ready(answerSeries), secondsChart)
        compose.onNodeWithTag("enter-open-response").performClick()
        compose.onNodeWithText("such as 2d, 1.5h, 45m").assertExists()
        compose.onNodeWithTag("enter-value-response").performTextInput("1h ")
        compose.onNodeWithTag("enter-value-response").performTextInput("30m")
        assertEquals("1h 30m", typed("enter-value-response"))
        save("response")
        waitFor("enter-result-response")
        assertEquals(listOf(NumberInput("response", LocalDate.of(2026, 11, 24), BigDecimal("5400"))), fake.entered.toList())
        compose.onNodeWithTag("enter-result-response").assertTextEquals("Saved 1.5h for Nov 24.")
    }

    @Test fun aNumberOfAKpiInSecondsThatIsNoDurationSaysHowItIsWrittenAndSendsNothing() {
        val fake = FakeNumbers(); show(fake, ready(answerSeries), secondsChart)
        compose.onNodeWithTag("enter-open-response").performClick()
        compose.onNodeWithTag("enter-value-response").performTextInput("5400")
        save("response")
        compose.onNodeWithTag("enter-result-response").assertTextEquals("Write days, hours and minutes, such as 2d, 1.5h, 1h 30m or 45m.")
        assertTrue(fake.entered.isEmpty())
        assertEquals("5400", typed("enter-value-response"))
    }

    @Test fun aMistakeIsSaidBeforeAnythingIsSentAndTheTypedNumberStays() {
        val fake = FakeNumbers(); show(fake)
        enter("revenue", "1e3")
        save("revenue")
        compose.onNodeWithTag("enter-result-revenue").assertTextContains("The number must be written with digits", substring = true)
        assertEquals("1e3", typed("enter-value-revenue"))
        assertTrue(fake.entered.isEmpty())
        assertEquals(0, ended.get())
    }

    @Test fun aFullMeasureIsSaidInTheFormsOwnWords() = says(NumberWrite.Refused(409, "x"), "This measure already has 5,000 numbers, the most the node keeps.")
    @Test fun aNonOwnerIsToldOnlyTheOwnerCanEnter() = says(NumberWrite.Refused(403, ""), "Only the owner can enter numbers.")
    @Test fun aRefusalOfTheNodeIsQuotedWithItsReason() = says(NumberWrite.Refused(400, "no such day"), "The node did not accept it: “no such day”")
    @Test fun aGoneKpiIsSaidByTheStatus() = says(NumberWrite.Refused(404, ""), "It is no longer there. Open the page again to check.")
    @Test fun anUnreachableNodeIsSaid() = says(NumberWrite.Failed(Failure.TRANSPORT), "The node cannot be reached. Try again in a moment.")
    @Test fun aSignInThatEndedIsSaid() = says(NumberWrite.Failed(Failure.NOT_ADMITTED), "Your sign-in expired. Reload to sign in again.")

    @Test fun anAnswerThatDidNotComeSaysItIsNotKnownKeepsTheNumberAndReadsTheNumbersAgain() {
        says(NumberWrite.NotKnown, "It is not known whether this took effect.")
        assertEquals("5", typed("enter-value-revenue"))
        assertEquals("it may have gone out, so the page reads again", 1, ended.get())
    }

    @Test fun aRefusedEntryDoesNotEndTheReadOfTheNumbers() {
        says(NumberWrite.Refused(409, "x"), "This measure already has 5,000 numbers, the most the node keeps.")
        assertEquals(0, ended.get())
    }

    @Test fun aSecondPressWhileOneEntryIsUnderWayDoesNothing() {
        val fake = FakeNumbers(); fake.gate = CountDownLatch(1); show(fake)
        enter("revenue", "5")
        save("revenue")
        compose.waitUntil(5_000) { fake.entered.size == 1 }
        compose.onNodeWithTag("enter-save-revenue").assertIsNotEnabled()
        fake.gate!!.countDown()
        waitFor("enter-result-revenue")
        assertEquals(1, fake.entered.size)
    }

    @Test fun theResultOfOneKpiIsNotSaidInTheFormOfAnother() {
        val fake = FakeNumbers(); show(fake)
        compose.onNodeWithTag("enter-open-activation").performClick()
        enter("revenue", "5")
        save("revenue")
        waitFor("enter-result-revenue")
        compose.onNodeWithTag("enter-result-activation").assertDoesNotExist()
    }

    @Test fun theHistoryIsReadOnceUnfoldedAndMarksTheEntryALaterOneReplaced() {
        val fake = FakeNumbers()
        fake.history = NumberHistoryRead.Ready(listOf(NumberEntry("revenue", "2026-11-20", 1_350_000.0, "2026-11-20T10:00:00Z"),
            NumberEntry("revenue", "2026-11-20", 1_300_000.0, "2026-11-20T09:00:00Z"), NumberEntry("revenue", "2026-11-19", 1_000_000.0, "2026-11-19T09:00:00Z")))
        show(fake)
        assertEquals(0, fake.historyCalls.get())
        compose.onNodeWithTag("history-toggle-revenue").performClick()
        waitFor("history-entry-revenue-0")
        compose.onNodeWithTag("history-replaced-revenue-0").assertDoesNotExist()
        compose.onNodeWithTag("history-replaced-revenue-1").assertTextEquals("Replaced by a later entry")
        compose.onNodeWithTag("history-replaced-revenue-2").assertDoesNotExist()
        compose.onNodeWithTag("history-toggle-revenue").assertTextEquals("Hide history")
        compose.onNodeWithTag("history-toggle-revenue").performClick()
        compose.onNodeWithTag("history-revenue").assertDoesNotExist()
    }

    @Test fun anEmptyHistoryIsSaid() {
        val fake = FakeNumbers(); show(fake)
        compose.onNodeWithTag("history-toggle-revenue").performClick()
        waitFor("history-empty-revenue")
        compose.onNodeWithTag("history-empty-revenue").assertTextEquals("No number has been entered yet.")
    }

    @Test fun aNodeThatRefusesTheHistoryShowsNothingOfIt() {
        compose.setContent {
            InboxTheme {
                val words = OrganizationWords.forLanguage("en")
                HistoryContent(NumberHistoryRead.Denied, KPI, OutcomeUi(words, OutcomeFormat(Locale.ENGLISH, words)) {}) {}
            }
        }
        compose.onNodeWithTag("history-revenue").assertExists()
        compose.onNodeWithTag("history-loading").assertDoesNotExist()
        compose.onNodeWithTag("history-empty-revenue").assertDoesNotExist()
        compose.onNodeWithTag("history-failed-revenue").assertDoesNotExist()
    }

    @Test fun aNodeThatRefusesTheHistoryIsAskedOnceAndShowsNothingOfIt() {
        val fake = FakeNumbers(); fake.history = NumberHistoryRead.Denied; show(fake)
        compose.onNodeWithTag("history-toggle-revenue").performClick()
        compose.waitUntil(5_000) { exists("history-revenue") && !exists("history-loading") }
        compose.onNodeWithTag("history-empty-revenue").assertDoesNotExist()
        compose.onNodeWithTag("history-failed-revenue").assertDoesNotExist()
        assertEquals(1, fake.historyCalls.get())
    }

    @Test fun aFailedHistoryHasARetryThatReadsItAgain() {
        val fake = FakeNumbers(); fake.history = NumberHistoryRead.Failed(Failure.TRANSPORT); show(fake)
        compose.onNodeWithTag("history-toggle-revenue").performClick()
        waitFor("history-retry-revenue")
        compose.onNodeWithText("This page could not be loaded.").assertExists()
        val before = fake.historyCalls.get()
        fake.history = NumberHistoryRead.Ready(emptyList())
        compose.onNodeWithTag("history-retry-revenue").performClick()
        waitFor("history-empty-revenue")
        assertTrue(fake.historyCalls.get() > before)
    }

    @Test fun anEntryThatMayHaveGoneOutReadsTheOpenHistoryAgain() {
        val fake = FakeNumbers(); show(fake)
        compose.onNodeWithTag("history-toggle-revenue").performClick()
        waitFor("history-empty-revenue")
        val before = fake.historyCalls.get()
        enter("revenue", "5")
        save("revenue")
        compose.waitUntil(5_000) { fake.historyCalls.get() > before }
    }

    private fun says(write: NumberWrite, sentence: String) {
        val fake = FakeNumbers().also { it.answer = { write } }; show(fake)
        enter("revenue", "5")
        save("revenue")
        waitFor("enter-result-revenue")
        compose.onNodeWithTag("enter-result-revenue").assertTextEquals(sentence)
    }
}

/** An owner's node that records what it is asked and answers as it is told; an entry waits at [gate] when there is one. */
internal class FakeNumbers : OutcomeNumbers {
    val entered = CopyOnWriteArrayList<NumberInput>()
    val historyCalls = AtomicInteger()
    @Volatile var gate: CountDownLatch? = null
    @Volatile var history: NumberHistoryRead = NumberHistoryRead.Ready(emptyList())
    @Volatile var answer: (NumberInput) -> NumberWrite = { NumberWrite.Done(NumberEntry(it.kpi, it.date.toString(), it.value.toDouble(), "2026-11-24T10:00:00Z")) }

    override fun history(org: String, kpi: String): NumberHistoryRead { historyCalls.incrementAndGet(); return history }
    override fun enter(org: String, input: NumberInput): NumberWrite { entered += input; gate?.await(); return answer(input) }
}
