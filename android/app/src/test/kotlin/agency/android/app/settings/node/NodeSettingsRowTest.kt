package agency.android.app.settings.node

import agency.android.app.admission.NodeFactsHomeNode
import agency.android.app.snapshot
import agency.android.inbox.InboxReading
import agency.android.inbox.inboxReading
import agency.android.app.desk.HostState
import agency.android.client.node.Failure
import agency.android.client.node.NodeFailure
import agency.android.client.reading.Reading
import agency.android.inbox.InboxTheme
import agency.android.settings.*
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class NodeSettingsRowTest {
    @get:Rule val compose = createComposeRule()
    private val words = SettingsWords.forLanguage("en")
    private var asked = 0
    private var version: () -> String = { "0.8.0" }
    private val facts = NodeFactsHomeNode { asked++; version() }

    private var changed = 0

    private fun rowOf(host: HostState) = nodeSettingsRow(host, words) { changed++ }

    private fun valueOf(read: InboxReading) =
        rowOf(HostState(address = "https://node.example", nodeFacts = facts, read = read))!!.value

    private fun show(host: HostState) = compose.setContent {
        InboxTheme {
            val row = rowOf(host)
            SettingsScreen(listOfNotNull(row?.let { SettingsSection(SettingsGroup.CONNECTIONS, listOf(it)) }), words, true)
        }
    }

    @Test fun thereIsNoRowOnlyWhereNothingIsConnected() {
        assertNull(rowOf(HostState(address = null, nodeFacts = facts)))
        assertNotNull(rowOf(HostState(address = "https://node.example", nodeFacts = null)))
        assertNotNull(rowOf(HostState(address = "not an origin", nodeFacts = facts)))
    }

    @Test fun aNodeThatIsNotAskedForItsVersionStillHasTheWayToAnotherNode() {
        show(HostState(address = "https://node.example", nodeFacts = null))
        compose.onNodeWithText("Home node").performClick()
        compose.onNodeWithText("Version").assertDoesNotExist()
        compose.onNodeWithText("Change home node").performClick()
        assertEquals(1, changed)
        assertEquals(0, asked)
    }

    @Test fun theRowIsNamedAndSaysWhatItIsForAndTheValueFollowsTheInboxRead() {
        val row = rowOf(HostState(address = "https://node.example", nodeFacts = facts))!!
        assertEquals("node", row.id)
        assertEquals("Home node", row.title)
        assertEquals("Your own gateway. Everything with the team goes through it.", row.about)
        assertEquals(Reading.Loading, row.value)
        val whole = inboxReading(snapshot())
        assertTrue(whole is Reading.Complete)
        assertEquals(Reading.Complete("Connected"), valueOf(whole))
        val unread = Reading.Unreadable(emptyList<agency.android.client.reading.Failure<Nothing>>())
        assertTrue(valueOf(unread) is Reading.Unreadable)
        assertTrue("only a whole read says the node answers", valueOf(Reading.Partial(snapshot(), emptyList())) is Reading.Unreadable)
    }

    @Test fun theVersionIsNotAskedForUntilTheRowIsOpenedAndThenOnce() {
        show(HostState(address = "https://node.example:8443", nodeFacts = facts))
        compose.onNodeWithText("Home node").assertExists()
        assertEquals(0, asked)
        compose.onNodeWithText("Home node").performClick()
        compose.waitUntil(5000) { compose.onAllNodesWithText("0.8.0").fetchSemanticsNodes().isNotEmpty() }
        assertEquals(1, asked)
        compose.onNodeWithText("node.example:8443").assertExists()
        compose.onNodeWithText("https://node.example:8443").assertDoesNotExist()
        compose.onNodeWithText("Address").assertExists()
        compose.onNodeWithText("Version").assertExists()
        compose.onNodeWithText("State").assertExists()
    }

    @Test fun aVersionNotYetAnsweredIsABarAndThenTheText() {
        val answer = java.util.concurrent.CountDownLatch(1)
        version = { check(answer.await(10, java.util.concurrent.TimeUnit.SECONDS)); "0.8.0" }
        show(HostState(address = "https://node.example", nodeFacts = facts))
        compose.onNodeWithText("Home node").performClick()
        compose.waitUntil(5000) { compose.onAllNodesWithTag("node-version-loading", useUnmergedTree = true).fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithText("0.8.0").assertDoesNotExist()
        answer.countDown()
        compose.waitUntil(5000) { compose.onAllNodesWithText("0.8.0").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithTag("node-version-loading", useUnmergedTree = true).assertDoesNotExist()
    }

    @Test fun aVersionTheNodeDidNotGiveIsSaidToBeUnreadableAndNeverDrawn() {
        version = { throw NodeFailure(Failure.INVALID_RESPONSE) }
        show(HostState(address = "https://node.example", nodeFacts = facts))
        compose.onNodeWithText("Home node").performClick()
        compose.waitUntil(5000) { compose.onAllNodesWithText("Could not be read").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithTag("node-version-loading", useUnmergedTree = true).assertDoesNotExist()
        compose.onNodeWithText("node.example").assertExists()
    }

    @Test fun aFailureThatIsNotTheNodesIsAlsoUnreadableAndDoesNotEndTheApp() {
        version = { throw IllegalStateException("socket closed") }
        show(HostState(address = "https://node.example", nodeFacts = facts))
        compose.onNodeWithText("Home node").performClick()
        compose.waitUntil(5000) { compose.onAllNodesWithText("Could not be read").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithText("socket closed", substring = true).assertDoesNotExist()
    }

    @Test fun hostOfIsTheNodesHostAndPortOrNothing() {
        assertEquals("node.example", hostOf("https://node.example"))
        assertEquals("node.example:8443", hostOf("https://node.example:8443"))
        assertNull(hostOf(""))
        assertNull(hostOf("not an origin"))
    }
}
