package agency.android.organization.state

import agency.android.client.organization.UnitPageReads
import agency.android.client.organization.state.*
import agency.android.inbox.InboxTheme
import agency.android.organization.*
import androidx.compose.runtime.*
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import java.time.Clock
import java.time.Instant
import java.time.ZoneOffset
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import kotlin.coroutines.EmptyCoroutineContext
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class UnitPageRouteTest {
    @get:Rule val compose = createComposeRule()
    @Test fun closingTheUnitPageDropsBothLateReads() {
        val started = CountDownLatch(2)
        val release = CountDownLatch(1)
        val completed = CountDownLatch(2)
        var open by mutableStateOf(true)
        val source = object : UnitStates {
            override fun waiting(org: String, team: String) = agency.android.client.organization.state.UnitRead.Denied
            override fun people(org: String, team: String, viewer: String?) = agency.android.client.organization.state.UnitRead.Denied
            override fun agents(org: String, team: String): UnitRead<List<AgentState>> {
                waitForRelease(); return UnitRead.Ready(emptyList())
            }
            override fun activity(org: String, team: String, since: String): UnitRead<ActivityPage> {
                waitForRelease()
                return UnitRead.Ready(ActivityPage("2026-12-04T10:00:00Z", listOf(UnitEvent.Message(
                    "one", "2026-12-04T10:00:00Z", "a", "b", "Old session text")), false, "2026-12-04T10:00:00Z"))
            }
            private fun waitForRelease() {
                started.countDown()
                try { check(release.await(10, TimeUnit.SECONDS)) } finally { completed.countDown() }
            }
        }
        compose.setContent { InboxTheme { if (open) UnitPageRoute(sample(), "Product", UnitPageReads(source), true) { open = false } } }
        try {
            assertTrue(started.await(5, TimeUnit.SECONDS))
            compose.onNodeWithText("Units").performClick()
            // The reads end only once the page is gone and nothing waits to be drawn: the test rule resumes a read on the thread it
            // ends on and applies the pending changes there, so a read that ends while the close is drawn would touch the views from
            // that thread.
            compose.waitForIdle()
            compose.onNodeWithTag("unit-page").assertDoesNotExist()
        } finally { release.countDown() }
        assertTrue(completed.await(5, TimeUnit.SECONDS))
        compose.waitForIdle()
        compose.onNodeWithTag("unit-page").assertDoesNotExist()
        compose.onNodeWithText("Old session text").assertDoesNotExist()
    }
    @Test fun theFirstActivityReadStartsAnHourBeforeTheClockItIsGiven() {
        val asked = mutableListOf<String>()
        val source = object : UnitStates {
            override fun waiting(org: String, team: String) = agency.android.client.organization.state.UnitRead.Denied
            override fun people(org: String, team: String, viewer: String?) = agency.android.client.organization.state.UnitRead.Denied
            override fun agents(org: String, team: String) = UnitRead.Ready(emptyList<AgentState>())
            override fun activity(org: String, team: String, since: String): UnitRead<ActivityPage> {
                asked += since; return UnitRead.Unavailable
            }
        }
        val clock = Clock.fixed(Instant.parse("2026-12-04T11:00:00Z"), ZoneOffset.UTC)
        compose.setContent { InboxTheme { UnitPageRoute(sample(), "Product", UnitPageReads(source), true, EmptyCoroutineContext, clock = clock) {} } }
        compose.waitForIdle()
        // An hour before the clock, less the one second each read reaches back so that an event at its start is not lost.
        assertEquals("2026-12-04T09:59:59Z", asked.first())
    }
    @Test fun aNewSourceCannotReuseTheOldSourcesEvents() {
        var source by mutableStateOf(source("First session"))
        compose.setContent { InboxTheme { UnitPageRoute(sample(), "Product", UnitPageReads(source), true, EmptyCoroutineContext) {} } }
        compose.onNodeWithText("First session").assertExists()
        compose.runOnIdle { source = source("Second session") }
        compose.onNodeWithText("Second session").assertExists()
        compose.onNodeWithText("First session").assertDoesNotExist()
    }
    @Test fun aTeamAddedToTheSameUnitGetsItsOwnReading() {
        var chart by mutableStateOf(sample().copy(units = listOf(unit("Product"))))
        val source = source("New team event")
        compose.setContent { InboxTheme { UnitPageRoute(chart, "Product", UnitPageReads(source), true, EmptyCoroutineContext) {} } }
        compose.onNodeWithText("Nothing has happened in this unit yet.").assertExists()
        compose.runOnIdle { chart = sample() }
        compose.onNodeWithText("New team event").assertExists()
    }
    private fun source(text: String) = object : UnitStates {
        override fun waiting(org: String, team: String) = agency.android.client.organization.state.UnitRead.Denied
        override fun people(org: String, team: String, viewer: String?) = agency.android.client.organization.state.UnitRead.Denied
        override fun agents(org: String, team: String) = UnitRead.Ready(emptyList<AgentState>())
        override fun activity(org: String, team: String, since: String) = UnitRead.Ready(ActivityPage(
            "2026-12-04T10:00:00Z", listOf(UnitEvent.Message("one", "2026-12-04T10:00:00Z", "a", "b", text)), false, "2026-12-04T10:00:00Z"))
    }
    private fun sample() = chart().copy(units = listOf(unit("Product"), unit("App", "Product").copy(team = agency.android.client.organization.ChartTeam("node"))))
}
