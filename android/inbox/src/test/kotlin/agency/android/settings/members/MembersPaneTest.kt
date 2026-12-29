package agency.android.settings.members

import agency.android.client.organization.members.*
import agency.android.inbox.InboxTheme
import agency.android.settings.SettingsWords
import androidx.compose.runtime.*
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import java.time.Instant
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class MembersPaneTest {
    @get:Rule val compose = createComposeRule()
    private val words = SettingsWords.forLanguage("en")
    private val now = Instant.parse("2026-11-10T12:00:00Z")
    private val phone = MemberDevice("d1", "Phone", KeyKind.P256, Instant.parse("2026-11-10T11:55:00Z"))
    private val laptop = MemberDevice("d2", "Laptop", KeyKind.ED25519, Instant.parse("2026-11-02T09:30:00Z"))
    private val alice = OrgMember("alice", "Alice", MemberRole.MEMBER, "ops", false, null, listOf(phone, laptop))
    private val bob = OrgMember("bob", "Bob", MemberRole.ANSWERER, null, true, false, emptyList())
    private val carol = OrgMember("carol", "Carol", MemberRole.MEMBER, null, true, true, emptyList())
    private val seat = OrgParty("seat1", "Seat", "ops", listOf("billing", "scope"), listOf("alice", "ghost"))
    private val vendor = OrgParty("ext", "Vendor", null, emptyList(), emptyList())
    private val waiting = HeldChange("h1", "add member dave (Dave)", Instant.parse("2026-11-10T09:00:00Z"))
    private val acme = OrgPeople("acme", listOf(alice, bob, carol), listOf(seat), listOf(vendor), listOf(waiting))
    private val globex = OrgPeople("globex", emptyList(), emptyList(), emptyList())

    private fun show(vararg orgs: OrgPeople) = compose.setContent {
        InboxTheme { MembersPane(orgs.toList(), mapOf("acme" to "Acme", "globex" to "Globex"), words, now = { now }) }
    }

    @Test fun theAgentsAreCountedWithAWayToTheOrganizationAndTheAccountsThatOnlyRunTeamsAreNamed() {
        var opened = 0
        compose.setContent {
            InboxTheme {
                MembersPane(listOf(acme.copy(agents = 9, nodes = listOf(MemberNode("host", "Host")))), emptyMap(), words, now = { now },
                    onOpenOrganization = { opened++ })
            }
        }
        compose.onNodeWithTag("members-agent-count").assertTextEquals("Agents: 9")
        compose.onNodeWithTag("members-open-organization").performSemanticsAction(SemanticsActions.OnClick)
        assertEquals(1, opened)
        compose.onNodeWithTag("members-node-host").assertExists()
        compose.onNodeWithText("Runs teams only").assertExists()
    }

    @Test fun anOrgWithNoCountOfAgentsAndNoSuchAccountDrawsNeitherPart() {
        show(acme)
        compose.onNodeWithText("Agents").assertDoesNotExist()
        compose.onNodeWithTag("members-agent-count").assertDoesNotExist()
        compose.onNodeWithText("Nodes").assertDoesNotExist()
    }

    @Test fun theMembersAreNamedWithTheirRoleHowTheyAreListedAndTheirDevices() {
        show(acme)
        compose.onNodeWithText("Alice").assertExists()
        compose.onAllNodesWithText("Member").assertCountEquals(2)
        compose.onNodeWithText("Answers only").assertExists()
        compose.onAllNodesWithText("Department ops").assertCountEquals(2)
        compose.onNodeWithText("Phone, phone or app key, added 5 minutes ago").assertExists()
        compose.onNodeWithText("Laptop, browser or CLI key, added 8 days ago").assertExists()
        compose.onNodeWithText("Hosted by this node · No sign-in is set yet").assertExists()
        compose.onNodeWithText("Hosted by this node · A sign-in is set").assertExists()
        compose.onAllNodesWithText("No device yet.").assertCountEquals(2)
    }

    @Test fun aSeatPlacedInAUnitIsSaidByTheUnitsNameAloneAndWhereTheNamesAreNotKnownItSaysSoAndNoPlace() {
        val placed = OrgParty("dan", "Dan", "ops", emptyList(), emptyList(), unit = "dev")
        var org by mutableStateOf(globex.copy(seats = listOf(placed), unitLabels = mapOf("dev" to "Development")))
        compose.setContent { InboxTheme { MembersPane(listOf(org), emptyMap(), words, now = { now }) } }
        compose.onNodeWithText("Development").assertExists()
        compose.onNodeWithText("Department ops").assertDoesNotExist()
        compose.onNodeWithText("Could not load the units.").assertDoesNotExist()
        compose.runOnIdle { org = org.copy(unitLabels = emptyMap()) }
        compose.onNodeWithText("Development").assertDoesNotExist()
        compose.onNodeWithText("Department ops").assertDoesNotExist()
        compose.onNodeWithText("Could not load the units.").assertDoesNotExist()
        compose.runOnIdle { org = org.copy(unitLabels = null) }
        compose.onNodeWithText("Could not load the units.").assertExists()
        compose.onNodeWithText("Department ops").assertDoesNotExist()
        compose.runOnIdle { org = org.copy(seats = listOf(placed.copy(unit = null))) }
        compose.onNodeWithText("Could not load the units.").assertDoesNotExist()
        compose.onNodeWithText("Department ops").assertExists()
    }

    @Test fun theSeatsAndTheExternalPartiesSayWhatToAskAndWhoAnswersAndNameThemByTheirLabels() {
        show(acme)
        compose.onNodeWithText("Seat").assertExists()
        compose.onNodeWithText("Ask about: billing, scope").assertExists()
        compose.onNodeWithText("Answered by Alice, ghost").assertExists()
        compose.onNodeWithText("Vendor").assertExists()
        compose.onNodeWithText("Nothing to ask about is stated.").assertExists()
        compose.onNodeWithText("The team’s owner answers.").assertExists()
    }

    @Test fun theChangesThatWaitForTheRootKeyAreListedWithTheirWordsAndHowLongAgo() {
        show(acme)
        compose.onNodeWithText("Waiting for the root key").assertExists()
        compose.onNodeWithText("These changes reached this node and wait for its owner to sign them:").assertExists()
        compose.onNodeWithText("add member dave (Dave), received 3 hours ago").assertExists()
        compose.onNodeWithText("Nothing waits for the root key.").assertDoesNotExist()
    }

    @Test fun whenNothingWaitsTheSectionSaysSo() {
        show(globex)
        compose.onNodeWithText("Waiting for the root key").assertExists()
        compose.onNodeWithText("Nothing waits for the root key.").assertExists()
        compose.onNodeWithText("These changes reached this node and wait for its owner to sign them:").assertDoesNotExist()
    }

    @Test fun theWordsOfAHeldChangeAreDrawnAsPlainTextWithNoLink() {
        val link = HeldChange("h2", "see https://evil.example now", Instant.parse("2026-11-10T11:59:40Z"))
        show(OrgPeople("acme", emptyList(), emptyList(), emptyList(), listOf(link)))
        val node = compose.onNodeWithTag("held-h2").fetchSemanticsNode()
        assertFalse(node.config.contains(SemanticsActions.OnClick))
        assertFalse(node.config.contains(SemanticsActions.OnLongClick))
    }

    @Test fun anEmptyListSaysSoInItsOwnWords() {
        show(globex)
        compose.onNodeWithText("This org has no members.").assertExists()
        compose.onNodeWithText("No seat is open.").assertExists()
        compose.onNodeWithText("The org has no external party.").assertExists()
    }

    @Test fun aPickerStandsOnlyWhereThereIsMoreThanOneOrg() {
        show(acme)
        compose.onNodeWithTag("members-org-acme").assertDoesNotExist()
    }

    @Test fun theOrgIsChosenAmongTheOnesTheOwnerCanRead() {
        show(acme, globex)
        compose.onNodeWithTag("members-org-acme").assertExists()
        compose.onNodeWithTag("members-org-globex").assertExists()
        compose.onNodeWithText("Alice").assertExists()
        compose.onNodeWithTag("members-org-globex").performClick()
        compose.onNodeWithText("Alice").assertDoesNotExist()
        compose.onNodeWithText("This org has no members.").assertExists()
        compose.onNodeWithTag("members-org-acme").performClick()
        compose.onNodeWithText("Alice").assertExists()
    }

    @Test fun whatSomeoneWroteIsPlainTextWithNoActionAndNoLink() {
        val link = OrgMember("m", "see https://evil.example now", MemberRole.MEMBER, null, false, null, emptyList())
        show(OrgPeople("acme", listOf(link), emptyList(), emptyList()))
        val node = compose.onNodeWithText("see https://evil.example now").fetchSemanticsNode()
        assertFalse(node.config.contains(SemanticsActions.OnClick))
        assertFalse(node.config.contains(SemanticsActions.OnLongClick))
    }
}
