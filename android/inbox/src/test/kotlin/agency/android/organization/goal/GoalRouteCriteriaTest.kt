package agency.android.organization.goal

import agency.android.client.node.Failure
import agency.android.client.organization.outcomes.*
import agency.android.inbox.InboxTheme
import androidx.compose.runtime.*
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class GoalRouteCriteriaTest {
    @get:Rule val compose = createComposeRule()
    @Test fun hiddenNumbersAreNotReadAndDenialDoesNotPollOrRetryOnOpening() {
        var selected by mutableStateOf(false)
        val count = AtomicInteger()
        val source = object : OutcomeReads { override fun read(org: String): OutcomesRead { count.incrementAndGet(); return OutcomesRead.Denied } }
        compose.setContent { InboxTheme { GoalPanel(goalChart(), "app", rememberGoalNumbers(source, "acme", selected)) } }
        compose.waitForIdle(); assertEquals(0, count.get())
        compose.runOnIdle { selected = true }; compose.waitForIdle(); compose.waitUntil(5000) { count.get() == 1 }
        compose.onAllNodesWithTag("goal-numbers-loading").assertCountEquals(0)
        compose.mainClock.advanceTimeBy(120_001); compose.waitForIdle(); assertEquals(1, count.get())
        compose.runOnIdle { selected = false }; compose.waitForIdle()
        compose.runOnIdle { selected = true }; compose.waitForIdle(); assertEquals(1, count.get())
    }
    @Test fun aLateOldAnswerCannotReplaceTheNewSourcesFailure() {
        val started = CountDownLatch(1); val release = CountDownLatch(1); val finished = CountDownLatch(1)
        val old = object : OutcomeReads { override fun read(org: String): OutcomesRead {
            started.countDown(); check(release.await(10, TimeUnit.SECONDS)); finished.countDown(); return OutcomesRead.Ready(
                Outcomes(org, 90, "2026-09-02", "2026-11-30", listOf(KpiSeries(kpi("sales"), listOf(KpiPoint("2026-11-30", 777.0))))))
        } }
        var source by mutableStateOf<OutcomeReads>(old)
        val fresh = object : OutcomeReads { override fun read(org: String) = OutcomesRead.Failed(Failure.TRANSPORT) }
        try {
            compose.setContent { InboxTheme { GoalPanel(goalChart(), "app", rememberGoalNumbers(source, "acme", true)) } }
            compose.waitUntil(5000) { started.count == 0L }
            compose.runOnIdle { source = fresh }
            compose.waitUntil(5000) { compose.onAllNodesWithText("The numbers of the KPIs could not be read.").fetchSemanticsNodes().isNotEmpty() }
            release.countDown(); assertTrue(finished.await(5, TimeUnit.SECONDS)); compose.waitForIdle()
            compose.onNodeWithText("777").assertDoesNotExist()
            compose.onNodeWithText("The numbers of the KPIs could not be read.").assertExists()
        } finally { release.countDown() }
    }
}
