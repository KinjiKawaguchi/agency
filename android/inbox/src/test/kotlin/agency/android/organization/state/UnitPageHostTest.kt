package agency.android.organization.state

import agency.android.client.organization.*
import agency.android.client.organization.state.*
import agency.android.inbox.InboxTheme
import agency.android.organization.*
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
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
class UnitPageHostTest {
    @get:Rule val compose = createComposeRule()
    @Test fun thePublicOrganizationRouteSuppliesTheStateReaderOnlyAfterANameOpens() {
        val reads = AtomicInteger()
        val source = object : Organizations {
            override val account = "alice"
            override val isGuest = false
            override val organizations = listOf(OrganizationRef("acme", "Acme"))
            override fun chart(org: String) = ChartRead.Ready(chart().copy(units = listOf(unit("App").copy(team = ChartTeam("node")))))
            private val states = object : UnitStates {
                override fun waiting(org: String, team: String) = agency.android.client.organization.state.UnitRead.Denied
                override fun people(org: String, team: String, viewer: String?) = agency.android.client.organization.state.UnitRead.Denied
                override fun agents(org: String, team: String): UnitRead<List<AgentState>> {
                    assertEquals("acme", org); assertEquals("App", team)
                    reads.incrementAndGet(); return UnitRead.Ready(emptyList())
                }
                override fun activity(org: String, team: String, since: String): UnitRead<ActivityPage> {
                    assertEquals("acme", org); assertEquals("App", team)
                    reads.incrementAndGet()
                    return UnitRead.Ready(ActivityPage("2026-12-04T10:00:00Z", emptyList(), false, "2026-12-04T10:00:00Z"))
                }
            }
            override val unitPage = UnitPageReads(states)
        }
        compose.setContent { InboxTheme { OrganizationTreeRoute("session", { source }, null, EmptyCoroutineContext) } }
        compose.onNodeWithText("App").assertExists()
        assertEquals(0, reads.get())
        compose.onNodeWithText("App").performClick()
        compose.onNodeWithText("State").assertIsSelected()
        compose.waitForIdle()
        assertTrue(reads.get() >= 2)
        compose.onNodeWithText("No agent gives a state.").assertExists()
        compose.onNodeWithText("Nothing has happened in this unit yet.").assertExists()
    }
}
