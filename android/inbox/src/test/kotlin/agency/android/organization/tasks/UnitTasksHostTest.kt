package agency.android.organization.tasks

import agency.android.client.organization.*
import agency.android.client.organization.tasks.*
import agency.android.client.organization.state.*
import agency.android.inbox.InboxTheme
import agency.android.organization.*
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.util.concurrent.atomic.AtomicInteger

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class UnitTasksHostTest {
    @get:Rule val compose = createComposeRule()
    @Test fun thePublicOrganizationRouteSuppliesTasksOnlyAfterANameOpens() {
        val reads = AtomicInteger()
        val source = object : Organizations {
            override val account = "alice"
            override val isGuest = false
            override val organizations = listOf(OrganizationRef("acme", "Acme"))
            override fun chart(org: String) = ChartRead.Ready(agency.android.organization.tasks.chart().copy(units =
                agency.android.organization.tasks.chart().units.filter { it.id == "app" }.map { it.copy(parent = null) }))
            override val unitTasks = UnitTasks { org ->
                assertEquals("acme", org); reads.incrementAndGet()
                TasksRead.Ready(emptyAnswer().copy(teams = listOf(TeamTasks("app", emptyList(), listOf(item("1"))))))
            }
            override val unitStates = object : UnitStates {
                override fun agents(org: String, team: String): UnitRead<List<AgentState>> {
                    assertEquals("acme", org); assertEquals("app", team)
                    return UnitRead.Ready(emptyList())
                }
                override fun activity(org: String, team: String, since: String): UnitRead<ActivityPage> {
                    assertEquals("acme", org); assertEquals("app", team)
                    return UnitRead.Ready(ActivityPage("2026-12-04T10:00:00Z", emptyList(), false, "2026-12-04T10:00:00Z"))
                }
            }
        }
        compose.setContent { InboxTheme { OrganizationTreeRoute("session", { source }, null) } }
        compose.waitUntil(5000) { compose.onAllNodesWithText("app").fetchSemanticsNodes().isNotEmpty() }
        assertEquals(0, reads.get())
        compose.onNodeWithText("app").performClick()
        compose.onNodeWithText("State").assertIsSelected()
        // The read runs off the main thread, so the count rises before its answer is drawn: wait for the tab it shows, not for the call.
        compose.waitUntil(5000) { compose.onAllNodesWithText("Tasks").fetchSemanticsNodes().isNotEmpty() }
        assertEquals(1, reads.get())
        compose.onNodeWithText("Tasks").performClick()
        compose.waitUntil(5000) { compose.onAllNodesWithText("Task 1").fetchSemanticsNodes().isNotEmpty() }
    }
}
