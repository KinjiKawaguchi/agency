package agency.android.organization.state

import agency.android.client.organization.state.*
import agency.android.organization.*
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
class UnitPageRouteTest {
    @get:Rule val compose = createComposeRule()
    @Test fun closingTheUnitPageDropsBothLateReads() {
        val started = CountDownLatch(2)
        val release = CountDownLatch(1)
        val completed = CountDownLatch(2)
        var open by mutableStateOf(true)
        val source = object : UnitStates {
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
        compose.setContent { InboxTheme { if (open) UnitPageRoute(sample(), "Product", source, true, { open = false }) } }
        try {
            assertTrue(started.await(5, TimeUnit.SECONDS))
            compose.onNodeWithText("Units").performClick()
        } finally { release.countDown() }
        assertTrue(completed.await(5, TimeUnit.SECONDS))
        compose.waitForIdle()
        compose.onNodeWithTag("unit-page").assertDoesNotExist()
        compose.onNodeWithText("Old session text").assertDoesNotExist()
    }
    @Test fun aNewSourceCannotReuseTheOldSourcesEvents() {
        var source by mutableStateOf(source("First session"))
        compose.setContent { InboxTheme { UnitPageRoute(sample(), "Product", source, true, {}) } }
        compose.waitUntil(5000) { compose.onAllNodesWithText("First session").fetchSemanticsNodes().isNotEmpty() }
        compose.runOnIdle { source = source("Second session") }
        compose.waitUntil(5000) { compose.onAllNodesWithText("Second session").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithText("First session").assertDoesNotExist()
    }
    @Test fun aTeamAddedToTheSameUnitGetsItsOwnReading() {
        var chart by mutableStateOf(sample().copy(units = listOf(unit("Product"))))
        val source = source("New team event")
        compose.setContent { InboxTheme { UnitPageRoute(chart, "Product", source, true, {}) } }
        compose.onNodeWithText("Nothing has happened in this unit yet.").assertExists()
        compose.runOnIdle { chart = sample() }
        compose.waitUntil(5000) { compose.onAllNodesWithText("New team event").fetchSemanticsNodes().isNotEmpty() }
    }
    private fun source(text: String) = object : UnitStates {
        override fun agents(org: String, team: String) = UnitRead.Ready(emptyList<AgentState>())
        override fun activity(org: String, team: String, since: String) = UnitRead.Ready(ActivityPage(
            "2026-12-04T10:00:00Z", listOf(UnitEvent.Message("one", "2026-12-04T10:00:00Z", "a", "b", text)), false, "2026-12-04T10:00:00Z"))
    }
    private fun sample() = chart().copy(units = listOf(unit("Product"), unit("App", "Product").copy(team = agency.android.client.organization.ChartTeam("node"))))
}
