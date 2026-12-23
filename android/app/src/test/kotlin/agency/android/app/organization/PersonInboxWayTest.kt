package agency.android.app.organization

import agency.android.app.*
import agency.android.app.admission.*
import agency.android.app.desk.HostModel
import agency.android.app.desk.HostScreen
import agency.android.app.enrollment.Enrollment
import agency.android.client.organization.*
import agency.android.client.organization.state.*
import agency.android.inbox.InboxTheme
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** The way from the requests that wait on a person's page to the inbox, through the host's own screen. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp", application = AgencyApplication::class)
class PersonInboxWayTest {
    @get:Rule val compose = createComposeRule()

    private object OneRequestWaits : UnitStates {
        override fun view(org: String, team: String): UnitRead<TeamView> =
            UnitRead.Ready(TeamView({ UnitRead.Ready(emptyList()) }, { UnitRead.Ready(1) }, { UnitRead.Ready(emptyList()) }))
        override fun activity(org: String, team: String, since: String): UnitRead<ActivityPage> = UnitRead.Unavailable
    }

    private val chart = OrganizationChart("acme", "Acme", 1, 1, null, "alice",
        listOf(ChartUnit("product", "Product", null, "alice", null, ChartHolds(0, 0), null, null).copy(team = ChartTeam("node"))),
        listOf(ChartMember("alice", "Alice", ChartMemberKind.PERSON, "member", "product", null, listOf("product"), "product")))

    private fun node(): HomeNode = object : HomeNode by FakeNode(), OrganizationHomeNode {
        override val organizationSession = MutableStateFlow<Any>(Any())
        override fun organizations(): Organizations = object : Organizations {
            override val account = "alice"
            override val isGuest = false
            override val organizations = listOf(OrganizationRef("acme", "Acme"))
            override val unitPage = UnitPageReads(OneRequestWaits)
            override fun chart(org: String): ChartRead = ChartRead.Ready(chart)
        }
    }

    @Test fun theWayFromAPersonsPageOpensTheInbox() {
        val model = HostModel(Admission { node() }, Enrollment(FakeKeys()), Dispatchers.Main)
        compose.setContent { InboxTheme { HostScreen(model) } }
        compose.runOnIdle { model.connect("http://127.0.0.1:4700") }
        compose.waitForText("Make a key?")

        compose.onNodeWithText("Organization").performClick()
        compose.waitForText("Product")
        compose.onNodeWithText("Product").performClick()
        compose.waitForText("Head: Alice")
        compose.onNodeWithText("Head: Alice").performClick()
        compose.waitForText("See them in the Inbox")
        compose.onNodeWithText("See them in the Inbox").performScrollTo().performClick()

        compose.onNodeWithText("Make a key?").assertExists()
        compose.onNodeWithTag("member-page").assertDoesNotExist()
    }
}
