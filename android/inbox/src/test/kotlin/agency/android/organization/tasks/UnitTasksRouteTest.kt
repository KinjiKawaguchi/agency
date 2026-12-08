package agency.android.organization.tasks

import agency.android.client.organization.UnitPageReads
import agency.android.client.organization.state.*
import agency.android.client.organization.tasks.*
import agency.android.inbox.InboxTheme
import agency.android.organization.state.UnitPageRoute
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
import kotlin.coroutines.EmptyCoroutineContext

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class UnitTasksRouteTest {
    @get:Rule val compose = createComposeRule()
    @Test fun tasksTabComesWithItsContentAndRefusalRemovesOnlyTasks() {
        var source by mutableStateOf(UnitTasks { readyAnswer("Visible task") })
        compose.setContent { InboxTheme { UnitPageRoute(chart(), "app", UnitPageReads(states, tasks = source), true, EmptyCoroutineContext, onBack = {}) } }
        compose.waitUntil(5000) { compose.onAllNodesWithText("Tasks", substring = false).fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithText("Tasks").performClick()
        compose.onNodeWithText("Visible task").assertExists()
        compose.onNodeWithText("Budget").assertDoesNotExist()
        compose.onNodeWithText("New task").assertDoesNotExist()
        compose.runOnIdle { source = UnitTasks { TasksRead.Denied } }
        compose.waitUntil(5000) { compose.onAllNodesWithText("Tasks", substring = false).fetchSemanticsNodes().isEmpty() }
        compose.onNodeWithText("Visible task").assertDoesNotExist()
        compose.onNodeWithText("State").assertExists()
    }
    @Test fun refusedOrgIsNotPolledOrShownAsZero() {
        val calls = AtomicInteger()
        val source = UnitTasks { calls.incrementAndGet(); TasksRead.Denied }
        compose.setContent { InboxTheme { UnitPageRoute(chart(), "app", UnitPageReads(states, tasks = source), true, EmptyCoroutineContext, onBack = {}) } }
        compose.waitUntil(5000) { calls.get() == 1 }
        compose.mainClock.advanceTimeBy(65_000)
        compose.waitForIdle()
        assertEquals(1, calls.get())
        compose.onNodeWithText("Tasks", substring = false).assertDoesNotExist()
    }
    @Test fun aRefusalWhileTheTabIsOpenEndsItsReadsAndTheTab() {
        // The owner stays on Tasks: the tab is still the chosen one when the refusal comes, so only the refusal can end the reads.
        val calls = AtomicInteger()
        val source = UnitTasks { if (calls.incrementAndGet() == 1) readyAnswer("Visible task") else TasksRead.Denied }
        // Reads on the test's own dispatcher, so that a read the clock starts has happened when the count is checked.
        compose.setContent { InboxTheme { UnitPageRoute(chart(), "app", UnitPageReads(states, tasks = source), true, EmptyCoroutineContext, onBack = {}) } }
        compose.waitUntil(5000) { compose.onAllNodesWithText("Tasks", substring = false).fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithText("Tasks").performClick()
        compose.onNodeWithText("Visible task").assertExists()
        compose.mainClock.advanceTimeBy(31_000)
        compose.waitUntil(5000) { compose.onAllNodesWithText("Tasks", substring = false).fetchSemanticsNodes().isEmpty() }
        assertEquals(2, calls.get())
        compose.mainClock.advanceTimeBy(65_000)
        compose.waitForIdle()
        assertEquals(2, calls.get())
    }
    @Test fun replacedSourceDropsItsLateCompletionAndResetsTheRead() {
        val started = CountDownLatch(1); val release = CountDownLatch(1); val finished = CountDownLatch(1)
        var source by mutableStateOf(UnitTasks {
            started.countDown()
            try { check(release.await(10, TimeUnit.SECONDS)); readyAnswer("Old private text") }
            finally { finished.countDown() }
        })
        compose.setContent { InboxTheme { UnitPageRoute(chart(), "app", UnitPageReads(states, tasks = source), true, kotlinx.coroutines.Dispatchers.IO, onBack = {}) } }
        try {
            assertTrue(started.await(5, TimeUnit.SECONDS))
            compose.runOnIdle { source = UnitTasks { readyAnswer("New task text") } }
            compose.waitUntil(5000) { compose.onAllNodesWithText("Tasks", substring = false).fetchSemanticsNodes().isNotEmpty() }
            compose.onNodeWithText("Tasks").performClick()
            // A held read ends on its own thread, where the test rule applies the pending changes: release it on a settled screen.
            compose.waitForIdle()
        } finally { release.countDown() }
        assertTrue(finished.await(5, TimeUnit.SECONDS))
        compose.waitForIdle()
        compose.onNodeWithText("New task text").assertExists()
        compose.onNodeWithText("Old private text").assertDoesNotExist()
    }
    private fun readyAnswer(title: String) = TasksRead.Ready(emptyAnswer().copy(teams = listOf(
        TeamTasks("app", emptyList(), listOf(item("1").copy(title = title))))))
    private val states = object : UnitStates {
        override fun waiting(org: String, team: String) = agency.android.client.organization.state.UnitRead.Denied
        override fun people(org: String, team: String, viewer: String?) = agency.android.client.organization.state.UnitRead.Denied
        override fun agents(org: String, team: String) = UnitRead.Ready(emptyList<AgentState>())
        override fun activity(org: String, team: String, since: String) = UnitRead.Unavailable
    }
}
