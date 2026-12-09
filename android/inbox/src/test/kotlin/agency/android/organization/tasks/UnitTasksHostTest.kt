package agency.android.organization.tasks

import kotlin.coroutines.EmptyCoroutineContext
import agency.android.client.organization.*
import agency.android.client.organization.tasks.*
import agency.android.client.organization.progress.*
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
            private val tasks = UnitTasks { org ->
                assertEquals("acme", org); reads.incrementAndGet()
                TasksRead.Ready(emptyAnswer().copy(teams = listOf(TeamTasks("app", emptyList(), listOf(item("1"))))))
            }
            private val states = object : UnitStates {
                override fun waiting(org: String, team: String) = agency.android.client.organization.state.UnitRead.Denied
                override fun people(org: String, team: String, viewer: String?) = agency.android.client.organization.state.UnitRead.Denied
                override fun agents(org: String, team: String): UnitRead<List<AgentState>> {
                    assertEquals("acme", org); assertEquals("app", team)
                    return UnitRead.Ready(emptyList())
                }
                override fun activity(org: String, team: String, since: String): UnitRead<ActivityPage> {
                    assertEquals("acme", org); assertEquals("app", team)
                    return UnitRead.Ready(ActivityPage("2026-12-04T10:00:00Z", emptyList(), false, "2026-12-04T10:00:00Z"))
                }
            }
            override val unitPage = UnitPageReads(states, tasks = tasks)
        }
        compose.setContent { InboxTheme { OrganizationTreeRoute("session", { source }, null, EmptyCoroutineContext) } }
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
    @Test fun thePublicOrganizationRouteSuppliesProgressToTheProjectsView() {
        val reads = AtomicInteger()
        val base = agency.android.organization.tasks.chart()
        val source = object : Organizations {
            override val account = "alice"
            override val isGuest = false
            override val organizations = listOf(OrganizationRef("acme", "Acme"))
            override fun chart(org: String) = ChartRead.Ready(base.copy(units = base.units.filter { it.id == "app" }.map { it.copy(parent = null) }))
            private val tasks = UnitTasks {
                TasksRead.Ready(emptyAnswer().copy(teams = listOf(TeamTasks("app",
                    listOf(TaskProject(item("10", "inProgress").copy(title = "Readable screens"), emptyList())), emptyList()))))
            }
            private val progress = ProjectProgressReads { org ->
                assertEquals("acme", org); reads.incrementAndGet()
                ProgressRead.Ready(ProjectsProgress("acme", "2026-11-24T12:00:00Z", listOf(1, 3, 5, 12, 24),
                    listOf(ProjectProgress("app", "10", listOf(1, 0, 2, 0, 0), "2026-11-24T11:00:00Z")), emptyList(), emptyList()))
            }
            private val states = object : UnitStates {
                override fun waiting(org: String, team: String) = agency.android.client.organization.state.UnitRead.Denied
                override fun people(org: String, team: String, viewer: String?) = agency.android.client.organization.state.UnitRead.Denied
                override fun agents(org: String, team: String): UnitRead<List<AgentState>> = UnitRead.Ready(emptyList())
                override fun activity(org: String, team: String, since: String): UnitRead<ActivityPage> =
                    UnitRead.Ready(ActivityPage("2026-12-04T10:00:00Z", emptyList(), false, "2026-12-04T10:00:00Z"))
            }
            override val unitPage = UnitPageReads(states, tasks = tasks, progress = progress)
        }
        compose.setContent { InboxTheme { OrganizationTreeRoute("session", { source }, null, EmptyCoroutineContext) } }
        compose.waitUntil(5000) { compose.onAllNodesWithText("app").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithText("app").performClick()
        // The tab is drawn from an answer read off the main thread: wait for it before the click.
        compose.waitUntil(5000) { compose.onAllNodesWithText("Tasks").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithText("Tasks").performClick()
        compose.waitUntil(5000) { compose.onAllNodesWithText("Projects 1").fetchSemanticsNodes().isNotEmpty() }
        assertEquals(0, reads.get())
        compose.onNodeWithText("Projects 1").performClick()
        compose.waitUntil(5000) { compose.onAllNodesWithContentDescription("Readable screens: 3 progress items").fetchSemanticsNodes().isNotEmpty() }
        assertEquals(1, reads.get())
    }
}
