package agency.android.organization.budget

import agency.android.inbox.InboxTheme
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** Criteria for #3358, as the web's `Gauge` after #3388: a bar says the amount at its right end once. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class BudgetGaugeTest {
    @get:Rule val compose = createComposeRule()

    private fun gauge(end: Double, endLabel: String?, limitAt: Double) = compose.setContent {
        InboxTheme { BudgetGauge("A bar", 30.0, end, "0", endLabel, GaugeLimit(limitAt, "Budget $limitAt", caution = false)) }
    }

    @Test fun aLimitAtTheRightEndIsNamedOnceAboveAndTheEndWordIsLeftOut() {
        gauge(120.0, "Budget $120", 120.0)
        compose.onAllNodesWithText("Budget 120.0").assertCountEquals(1)
        compose.onAllNodesWithText("Budget $120").assertCountEquals(0)
        compose.onAllNodesWithText("0").assertCountEquals(1)
    }

    @Test fun aLimitShortOfTheEndIsNamedAboveAndTheEndUnder() {
        gauge(120.0, "Spent $150", 100.0)
        compose.onAllNodesWithText("Budget 100.0").assertCountEquals(1)
        compose.onAllNodesWithText("Spent $150").assertCountEquals(1)
    }
}
