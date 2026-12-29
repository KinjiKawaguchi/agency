package agency.android.app.desk

import agency.android.app.*
import agency.android.app.admission.*
import agency.android.app.enrollment.Enrollment
import agency.android.client.organization.*
import agency.android.inbox.InboxTheme
import agency.android.talk.TalkWords
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.ComposeContentTestRule
import androidx.compose.ui.test.junit4.createComposeRule
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp", application = AgencyApplication::class)
class HostShellTest {
    @get:Rule val compose = createComposeRule()
    private val inbox = TalkWords.forLanguage("en").text("nav.inbox")
    private fun open(node: HomeNode): HostModel {
        val model = HostModel(Admission { node }, Enrollment(FakeKeys()), Dispatchers.Main)
        compose.setContent { InboxTheme { HostScreen(model) } }
        compose.runOnIdle { model.connect("http://127.0.0.1:4700") }
        return model
    }
    /** Waits for the screen that connects to a home node, where the app is once it has left one. */
    private fun ComposeContentTestRule.waitForConnect() =
        waitUntil(5_000) { lookOrNotYet { onAllNodesWithTag("connect").fetchSemanticsNodes().isNotEmpty() } }
    @Test fun fourEntriesOpenTheirDestinations() {
        TalkTestNode().use { server ->
            val fake = FakeNode()
            val node = object : HomeNode by fake, ConversationHomeNode, OrganizationHomeNode {
                override val organizationSession = MutableStateFlow<Any>(Any())
                override fun conversations() = server.client()
                override fun organizations(): Organizations = object : Organizations {
                    override val account = "owner"
                    override val isGuest = false
                    override val organizations = emptyList<OrganizationRef>()
                    override fun chart(org: String): ChartRead = error("No organization to read")
                }
            }
            val model = open(node)
            compose.onNodeWithText("Organization").performClick()
            compose.waitForText("Nothing yet")
            compose.onNodeWithText("Make a key?").assertDoesNotExist()
            compose.onNodeWithText("Settings").performClick()
            compose.onNodeWithText(TalkWords.forLanguage("en").text("voice.use")).assertExists()
            compose.onNodeWithText("Talk").performClick()
            compose.onNodeWithText("Agents").assertExists()
            compose.onNodeWithText(inbox).performClick()
            compose.onNodeWithText("Make a key?").assertExists()
            compose.runOnIdle { model.disconnect() }
            compose.onNodeWithText("Settings").assertDoesNotExist()
        }
    }
    @Test fun theHomeNodeIsChangedFromItsRowInTheSettingsAndNotFromTheTopOfAScreen() {
        TalkTestNode().use { server ->
            val fake = FakeNode()
            val node = object : HomeNode by fake, ConversationHomeNode, OrganizationHomeNode {
                override val organizationSession = MutableStateFlow<Any>(Any())
                override fun conversations() = server.client()
                override fun organizations(): Organizations = object : Organizations {
                    override val account = "owner"
                    override val isGuest = false
                    override val organizations = emptyList<OrganizationRef>()
                    override fun chart(org: String): ChartRead = error("No organization to read")
                }
            }
            val model = open(node)
            compose.waitForText("Make a key?")
            compose.onNodeWithText("Change home node").assertDoesNotExist()
            listOf("Organization", "Settings", "Talk", inbox).forEach { entry ->
                compose.onNodeWithText(entry).performClick()
                compose.onNodeWithText("Change home node").assertDoesNotExist()
            }
            compose.onNodeWithText("Settings").performClick()
            compose.onNodeWithText("Home node").performClick()
            compose.onNodeWithText("Change home node").performScrollTo().performClick()
            // Nothing is kept on the phone, so the node is left at once, with no question.
            compose.waitForConnect()
        }
    }
    @Test fun aNodeThatSaysItsVersionHasItsRowInTheSettingsAndTheVersionIsReadWhenTheRowIsOpened() {
        var asked = 0
        val fake = FakeNode()
        val node = object : HomeNode by fake, NodeFactsHomeNode {
            override fun nodeVersion(): String { asked++; return "0.8.0" }
        }
        open(node)
        compose.onNodeWithText("Settings").performClick()
        compose.onNodeWithText("Home node").assertExists()
        assertEquals(0, asked)
        compose.onNodeWithText("Home node").performClick()
        compose.waitForText("0.8.0")
        assertEquals(1, asked)
        compose.onNodeWithText("127.0.0.1:4700").assertExists()
    }
    @Test fun aNodeThatGivesAPagesLibrariesGivesThemToTheInboxThroughTheState() {
        val asked = mutableListOf<String>()
        val node = object : HomeNode by FakeNode(), PageLibrariesHomeNode {
            override fun pageLibraryBytes(url: String): ByteArray? { asked += url; return "var x = 1".toByteArray() }
        }
        val model = open(node)
        compose.waitForText("Settings")
        assertEquals("var x = 1", String(model.state.value.pageLibraries!!.bytesOf("https://unpkg.com/acme@1.0.0/a.js")!!))
        assertEquals(listOf("https://unpkg.com/acme@1.0.0/a.js"), asked)
    }
    @Test fun aGuestIsGivenNoLibrariesEvenByANodeThatGivesThem() {
        val fake = FakeNode()
        fake.snapshot = fake.snapshot.copy(me = fake.snapshot.me.copy(isGuest = true))
        val node = object : HomeNode by fake, PageLibrariesHomeNode {
            override fun pageLibraryBytes(url: String): ByteArray? = "var x = 1".toByteArray()
        }
        val model = open(node)
        compose.waitForText("Settings")
        assertNull(model.state.value.pageLibraries)
    }
    @Test fun aNodeThatGivesNoLibrariesGivesTheInboxNone() {
        val model = open(FakeNode())
        compose.waitForText("Settings")
        assertNull(model.state.value.pageLibraries)
    }
    @Test fun anOwnerHasThePeopleRowInTheSettingsWithTheirCountAndTheOpenRowShowsThem() {
        val asked = mutableListOf<String>()
        val node = object : HomeNode by FakeNode(), OrganizationHomeNode {
            override val organizationSession = MutableStateFlow<Any>(Any())
            override fun organizations(): Organizations = object : Organizations {
                override val account = "alice"
                override val isGuest = false
                override val organizations = listOf(OrganizationRef("acme", "Acme"))
                override val members = agency.android.client.organization.members.OrgMembersSource { org ->
                    asked += org
                    val member = { id: String, label: String -> agency.android.client.organization.members.OrgMember(id, label,
                        agency.android.client.organization.members.MemberRole.MEMBER, null, false, null, emptyList()) }
                    agency.android.client.organization.members.MembersRead.Ready(agency.android.client.organization.members.OrgPeople(org,
                        listOf(member("alice", "Alice"), member("bob", "Bob")), emptyList(), emptyList()))
                }
                override fun chart(org: String): ChartRead = ChartRead.Unsupported
            }
        }
        open(node)
        compose.onNodeWithText("Settings").performClick()
        compose.waitForText("2 people")
        assertEquals(listOf("acme"), asked)
        compose.onNodeWithText("Members").performClick()
        compose.onNodeWithText("Alice").assertExists()
        compose.onNodeWithText("Bob").assertExists()
    }
    @Test fun aMemberHasTheDevicesRowWithTheirCountAndAGuestHasNone() {
        val fake = FakeNode()
        fake.devices = agency.android.client.pairing.DeviceList(listOf(
            agency.android.client.pairing.OrgDevices("acme", listOf(agency.android.client.pairing.Device("d1", "k1", "Phone"), agency.android.client.pairing.Device("d2", "k2", "Laptop"))),
            agency.android.client.pairing.OrgDevices("globex", listOf(agency.android.client.pairing.Device("d1", "k1", "Phone")))), emptyList())
        open(fake)
        compose.onNodeWithText("Settings").performClick()
        compose.waitForText("Browsers and apps that sign")
        compose.waitForText("2")
        compose.onNodeWithText("Browsers and apps that sign").performClick()
        compose.onNodeWithText("Phone").assertExists()
        compose.onNodeWithText("Laptop").assertExists()
        compose.onNodeWithText("k1").assertDoesNotExist()
    }
    @Test fun aMemberOfANodeThatSaysWhereItSendsNoticesHasTheRowWithTheCountAndAGuestHasNone() {
        val places = agency.android.client.notices.DestinationList(listOf(
            agency.android.client.notices.Destination(agency.android.client.notices.DestinationKind.BROWSER, "b1", "Chrome (MacBook)", java.time.Instant.now().minusSeconds(7200)),
            agency.android.client.notices.Destination(agency.android.client.notices.DestinationKind.APP, "a1", "Pixel", java.time.Instant.now().minusSeconds(86_400))))
        val member = object : HomeNode by FakeNode(), DestinationsHomeNode { override fun destinations() = places }
        open(member)
        compose.onNodeWithText("Settings").performClick()
        compose.waitForText("Where notices are sent")
        compose.waitForText("2")
        compose.onNodeWithText("Where notices are sent").performClick()
        compose.onNodeWithText("Chrome (MacBook)").assertExists()
        compose.onNodeWithText("Pixel").assertExists()
    }
    @Test fun aGuestHasNoNoticesRowEvenOnANodeThatSaysWhereItSendsThem() {
        val fake = FakeNode()
        fake.snapshot = agency.android.client.inbox.InboxSnapshot(
            agency.android.client.inbox.Me(agency.android.client.inbox.Account("alice", "Alice"), emptyList(), emptyList(), true), emptyList())
        var asked = 0
        val node = object : HomeNode by fake, DestinationsHomeNode { override fun destinations(): agency.android.client.notices.DestinationList { asked++; return agency.android.client.notices.DestinationList(emptyList()) } }
        open(node)
        compose.onNodeWithText("Settings").performClick()
        compose.onNodeWithText(TalkWords.forLanguage("en").text("voice.use")).assertExists()
        compose.onNodeWithText("Where notices are sent").assertDoesNotExist()
        assertEquals(0, asked)
    }
    @Test fun aNodeThatCannotSayWhereItSendsNoticesHasNoNoticesRow() {
        open(FakeNode())
        compose.onNodeWithText("Settings").performClick()
        compose.onNodeWithText("Where notices are sent").assertDoesNotExist()
    }
    @Test fun aMemberOfANodeThatSaysItsPluginsHasTheRowAndTurnsOneOnThroughTheNodesAnswer() {
        var isOn = false
        fun entry() = agency.android.client.organization.plugins.PluginEntry("maintenance", "Maintenance", "alerts", isOn, emptyList(), true, emptyList())
        val member = object : HomeNode by FakeNode(), PluginsHomeNode {
            override fun plugins() = agency.android.client.organization.plugins.PluginListRead.Ready(listOf(entry()))
            override fun switchPlugin(plugin: String, on: Boolean): agency.android.client.organization.plugins.PluginSwitch { isOn = on; return agency.android.client.organization.plugins.PluginSwitch.Done(entry()) }
        }
        open(member)
        compose.onNodeWithText("Settings").performClick()
        compose.waitForText("0 on")
        compose.onNodeWithText("Plugins").performClick()
        compose.onNodeWithText("Maintenance").assertExists()
        compose.onNodeWithTag("plugin-switch-maintenance").performClick()
        compose.waitForText("Turn off Maintenance")
        assertTrue(isOn)
    }
    @Test fun aGuestHasNoPluginsRowAndTheNodeIsNotAsked() {
        val fake = FakeNode()
        fake.snapshot = agency.android.client.inbox.InboxSnapshot(
            agency.android.client.inbox.Me(agency.android.client.inbox.Account("alice", "Alice"), emptyList(), emptyList(), true), emptyList())
        var asked = 0
        val node = object : HomeNode by fake, PluginsHomeNode {
            override fun plugins(): agency.android.client.organization.plugins.PluginListRead { asked++; return agency.android.client.organization.plugins.PluginListRead.Denied }
            override fun switchPlugin(plugin: String, on: Boolean) = agency.android.client.organization.plugins.PluginSwitch.NotKnown
        }
        open(node)
        compose.onNodeWithText("Settings").performClick()
        compose.onNodeWithText(TalkWords.forLanguage("en").text("voice.use")).assertExists()
        compose.onNodeWithText("Plugins").assertDoesNotExist()
        assertEquals(0, asked)
    }
    @Test fun aNodeThatHasNoPluginsToGiveHasNoPluginsRow() {
        val node = object : HomeNode by FakeNode(), PluginsHomeNode {
            override fun plugins() = agency.android.client.organization.plugins.PluginListRead.Denied
            override fun switchPlugin(plugin: String, on: Boolean) = agency.android.client.organization.plugins.PluginSwitch.NotKnown
        }
        open(node)
        compose.onNodeWithText("Settings").performClick()
        compose.waitForText("Plugins", present = false)
        compose.onNodeWithText("Plugins").assertDoesNotExist()
    }
    @Test fun addingThisAppToAnOrgFromTheSettingsSelectsThatOrgInThePairingCardAndShowsTheInbox() {
        val fake = FakeNode()
        val acme = fake.snapshot.teams.first()
        fake.snapshot = fake.snapshot.copy(me = fake.snapshot.me.copy(orgs = fake.snapshot.me.orgs + agency.android.client.inbox.Org("studio", "Studio", listOf(agency.android.client.inbox.Team("app", "App")))),
            teams = fake.snapshot.teams + acme.copy(view = acme.view.copy(org = "studio", requests = emptyList()), mine = emptyList()))
        val model = open(fake)
        compose.waitForText("Make a key?")
        assertEquals("acme", model.state.value.org)
        val shown = mutableListOf<agency.android.shell.AppEntry>()
        addThisAppTo(model, { shown += it })("studio")
        compose.waitUntil(5_000) { model.state.value.org == "studio" }
        assertEquals(listOf(agency.android.shell.AppEntry.INBOX), shown)
    }

    @Test fun aGuestHasNoDevicesRow() {
        val fake = FakeNode()
        fake.snapshot = agency.android.client.inbox.InboxSnapshot(
            agency.android.client.inbox.Me(agency.android.client.inbox.Account("alice", "Alice"), emptyList(), emptyList(), true), emptyList())
        open(fake)
        compose.onNodeWithText("Settings").performClick()
        compose.onNodeWithText(TalkWords.forLanguage("en").text("voice.use")).assertExists()
        compose.onNodeWithText("Browsers and apps that sign").assertDoesNotExist()
    }
    @Test fun aGuestHasTheNodeRowToLeaveByAndTheNodeIsNotAskedForItsVersion() {
        val fake = FakeNode()
        fake.snapshot = agency.android.client.inbox.InboxSnapshot(
            agency.android.client.inbox.Me(agency.android.client.inbox.Account("alice", "Alice"), emptyList(), emptyList(), true), emptyList())
        var asked = 0
        val node = object : HomeNode by fake, NodeFactsHomeNode { override fun nodeVersion(): String { asked++; return "0.8.0" } }
        open(node)
        compose.onNodeWithText("Settings").performClick()
        compose.onNodeWithText("Home node").performClick()
        compose.onNodeWithText("Change home node").assertExists()
        compose.onNodeWithText("Version").assertDoesNotExist()
        assertEquals(0, asked)
    }
    @Test fun aNodeThatCannotSayItsVersionHasTheNodeRowWithNoVersionLine() {
        open(FakeNode())
        compose.onNodeWithText("Settings").performClick()
        compose.onNodeWithText("Home node").performClick()
        compose.onNodeWithText("Change home node").assertExists()
        compose.onNodeWithText("Version").assertDoesNotExist()
    }
    @Test fun theHomeNodeIsStillChangedFromItsRowWhereTheNodeCannotBeRead() {
        val fake = FakeNode()
        val model = open(fake)
        compose.waitForText("Make a key?")
        // Each look is taken on an idle app: a wait that only reads the model never runs the main looper, where the read is made.
        compose.waitUntil(5_000) { compose.runOnIdle { !model.state.value.busy } }
        compose.runOnIdle {
            fake.onInbox = { throw agency.android.client.node.NodeFailure(agency.android.client.node.Failure.TRANSPORT) }
            model.refresh()
        }
        compose.waitUntil(5_000) { compose.runOnIdle { (model.state.value.read as? agency.android.client.reading.Reading.Complete)?.refreshFailed != null } }
        compose.onNodeWithText("Change home node").assertDoesNotExist()
        compose.onNodeWithText("Settings").performClick()
        compose.onNodeWithText("Home node").performClick()
        compose.onNodeWithText("Change home node").performScrollTo().performClick()
        compose.waitForConnect()
    }
    @Test fun leavingTalkNotifiesCaptureBeforeOpeningSettings() {
        TalkTestNode().use { server ->
            val fake = FakeNode()
            val model = open(object : HomeNode by fake, ConversationHomeNode {
                override fun conversations() = server.client()
            })
            compose.onNodeWithText("Talk").performClick()
            var stopped = 0
            compose.runOnIdle { model.talk.onNavigation { stopped++ } }
            compose.onNodeWithText("Settings").performClick()
            compose.runOnIdle { assertTrue(stopped > 0); assertFalse(model.talk.state.value.visible) }
            compose.onNodeWithText("Agents").assertDoesNotExist()
        }
    }
    @Test fun unavailableDestinationsAreAbsentAndSettingsRemainsAvailable() {
        open(FakeNode())
        compose.onNodeWithText("Organization").assertDoesNotExist()
        compose.onNodeWithText("Talk").assertDoesNotExist()
        compose.onNodeWithText("Settings").performClick()
        compose.onNodeWithText(TalkWords.forLanguage("en").text("voice.use")).assertExists()
    }
}
