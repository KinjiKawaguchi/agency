package agency.android.organization.outcomes

import agency.android.client.organization.outcomes.*
import agency.android.inbox.InboxTheme
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class ResultsPanelTest {
    @get:Rule val compose = createComposeRule()
    private val kpi = KpiInfo("sales", "Sales", "business", "count", "higher")

    @Test fun emptyResultsHaveTheirOwnWords() {
        compose.setContent { InboxTheme { ResultsPanel(ResultsNumbers.Answer(OutcomesRead.Ready(outcomes(emptyList()))) ) } }
        compose.onNodeWithText("This unit has no results yet").assertExists()
        compose.onNodeWithTag("unit-results").assertExists()
    }

    @Test fun aNumberInThePeriodShowsValueAndTrend() {
        val series = KpiSeries(kpi, listOf(KpiPoint("2026-01-02", 4.0)), null)
        compose.setContent { InboxTheme { ResultsPanel(ResultsNumbers.Answer(OutcomesRead.Ready(outcomes(listOf(series))))) } }
        compose.onNodeWithText("4").assertExists()
        compose.onNodeWithText("Last number entered: Jan 2").assertExists()
    }

    @Test fun noNumberInPeriodKeepsTheOlderBaseline() {
        val series = KpiSeries(kpi, emptyList(), KpiPoint("2025-12-01", 3.0))
        compose.setContent { InboxTheme { ResultsPanel(ResultsNumbers.Answer(OutcomesRead.Ready(outcomes(listOf(series))))) } }
        compose.onNodeWithText("No number in this period.").assertExists()
        compose.onNodeWithText("Last number: 3, Dec 1.").assertExists()
    }

    private fun outcomes(series: List<KpiSeries>) = Outcomes("acme", 90, "2025-12-01", "2026-02-28", series)
}
