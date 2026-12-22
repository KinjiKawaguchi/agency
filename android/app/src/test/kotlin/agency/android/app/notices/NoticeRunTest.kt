package agency.android.app.notices

import agency.android.app.FakeNode
import agency.android.app.admission.ConversationHomeNode
import agency.android.app.admission.HomeNode
import agency.android.app.admission.credentials.CredentialStore
import agency.android.app.admission.credentials.CredentialUnavailable
import agency.android.app.admission.credentials.KeptCredential
import agency.android.app.snapshot
import agency.android.client.inbox.RootChange
import agency.android.client.node.NodeAddress
import agency.android.client.notices.TeamNodeNotice
import agency.android.client.pairing.DeviceList
import agency.android.client.pairing.DeviceRequest
import agency.android.client.pairing.OrgDevices
import agency.android.client.talk.ConversationList
import agency.android.client.talk.Conversations
import agency.android.client.talk.TalkableAgent
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class NoticeRunTest {
    @get:Rule val folder = TemporaryFolder()

    private val address = NodeAddress.parse("https://node.example")
    private class Credentials(var kept: KeptCredential?, var fails: Boolean = false) : CredentialStore {
        var writes = 0
        var removals = 0
        override fun read(address: NodeAddress): KeptCredential? { if (fails) throw CredentialUnavailable(); return kept }
        override fun write(credential: KeptCredential) { writes++ }
        override fun remove(address: NodeAddress) { removals++ }
    }

    private class Talking(val node: FakeNode, var agents: List<TalkableAgent>) : HomeNode by node, ConversationHomeNode {
        override fun conversations() = object : Conversations {
            override val account = "alice"
            override val isGuest = false
            override val available = true
            override val canSearch = false
            override val canMarkRead = true
            override fun list() = ConversationList(agents, emptyList())
            override fun search(query: String) = error("a run does not search")
            override fun conversation(key: agency.android.client.talk.ConversationKey) = error("a run does not read a conversation")
            override fun markRead(key: agency.android.client.talk.ConversationKey, through: String) = error("a run never marks a conversation read")
            override fun send(submission: agency.android.client.talk.SignedMessageSubmission) = error("a run never sends")
        }
    }

    private fun agent(unread: Long?, text: String? = null) = TalkableAgent(
        "acme", "app", "App", "coder", "Coder", false, unread = unread,
        last = text?.let { agency.android.client.talk.LastEntry("2026-12-21T00:00:00Z", "reply", it) },
    )

    private val posted = mutableListOf<List<Notice>>()
    private val home get() = NoticeHomeFile(File(folder.root, "home"))
    private val told get() = ToldFiles(File(folder.root, "told.json"))

    private var on = NoticeKind.entries.toSet()

    private fun run(credentials: Credentials, node: HomeNode): NoticeRunResult =
        NoticeRun(home, credentials, told, { _, _ -> node }, { if (it.isNotEmpty()) posted += it }, { on }).run()

    private fun signedIn() = Credentials(KeptCredential(address, "alice", "token-1"))

    @Test fun withNoHomeOrNoKeptSignInItStopsAndWritesNothing() {
        assertEquals(NoticeRunResult.Stopped, run(signedIn(), FakeNode()))
        home.write(address.origin)
        assertEquals(NoticeRunResult.Stopped, run(Credentials(null), FakeNode()))
        assertTrue(posted.isEmpty())
        assertFalse(File(folder.root, "told.json").exists())
    }

    @Test fun aKeptSignInThatCannotBeReadEndsTheRunWithoutRemovingIt() {
        home.write(address.origin)
        val credentials = Credentials(KeptCredential(address, "alice", "token-1"), fails = true)
        assertEquals(NoticeRunResult.Stopped, run(credentials, FakeNode()))
        assertEquals(0, credentials.removals)
        assertEquals(0, credentials.writes)
    }

    @Test fun aNodeThatRefusesTheTokenEndsTheRunAndTheTokenStaysForTheAppToFind() {
        home.write(address.origin)
        val credentials = signedIn()
        val refusing = FakeNode().apply { onInbox = { throw agency.android.client.node.NodeFailure(agency.android.client.node.Failure.NOT_ADMITTED) } }
        assertEquals(NoticeRunResult.Stopped, run(credentials, refusing))
        assertEquals(0, credentials.removals)
        assertEquals(0, credentials.writes)
        assertTrue(posted.isEmpty())
    }

    @Test fun anotherAccountThanTheKeptOneStops() {
        home.write(address.origin)
        assertEquals(NoticeRunResult.Stopped, run(Credentials(KeptCredential(address, "bob", "token-1")), FakeNode()))
    }

    @Test fun theFirstRunRecordsAndTellsNothingAndTheNextOneTellsWhatIsNew() {
        home.write(address.origin)
        assertEquals(NoticeRunResult.Told(0), run(signedIn(), FakeNode()))
        assertEquals(setOf("acme/app/r-1", "acme/app/r-2"), told.read()?.requests)
        assertEquals(NoticeRunResult.Told(0), run(signedIn(), FakeNode()))
        told.write(Told("alice", setOf("acme/app/r-1"), emptySet(), emptyMap()))
        assertEquals(NoticeRunResult.Told(1), run(signedIn(), FakeNode()))
        assertEquals(listOf(Notice.Request("request/acme/app/r-2", "app", "Ship it?", NoticeTarget.Request("acme", "app", "r-2"))), posted.single())
    }

    @Test fun aNewDeviceIsToldByItsLabel() {
        home.write(address.origin)
        val node = FakeNode()
        run(signedIn(), node)
        node.devices = DeviceList(listOf(OrgDevices("acme", emptyList())), listOf(DeviceRequest("key", "d-9", "123456", "Pixel", "hardware")))
        assertEquals(NoticeRunResult.Told(1), run(signedIn(), node))
        assertEquals(listOf(Notice.Device("device/d-9", "Pixel")), posted.single())
    }

    private fun holding(node: FakeNode, vararg handles: String) {
        node.snapshot = node.snapshot.copy(me = node.snapshot.me.copy(rootChanges = handles.map {
            RootChange(it, "acme", "addMember", "add member Bob", "2026-12-22T00:00:00Z", member = "bob", label = "Bob")
        }))
    }

    @Test fun aHeldChangeMakesOneNoticeThatSaysItsOrgAndNothingOfTheChange() {
        home.write(address.origin)
        val node = FakeNode()
        run(signedIn(), node)
        holding(node, "h-0123")
        assertEquals(NoticeRunResult.Told(1), run(signedIn(), node))
        assertEquals(NoticeRunResult.Told(0), run(signedIn(), node))
        val notice = posted.single().single()
        // The digits are the node's own for this handle (`notice_id_of` in agency-core).
        assertEquals(Notice.HeldChange("root/acme/86dde98cf540b29e", "Acme"), notice)
        val shown = listOf("en", "ja").map { NoticeWords.forLanguage(it) }.flatMap { listOf(it.title(notice), it.body(notice).orEmpty()) } + notice.tag + told.read().toString()
        assertFalse(shown.any { "Bob" in it || "bob" in it || "h-0123" in it })
    }

    @Test fun aHeldChangeMakesNoNoticeWhenItsSwitchIsOff() {
        home.write(address.origin)
        val node = FakeNode()
        run(signedIn(), node)
        on = NoticeKind.entries.toSet() - NoticeKind.HELD_CHANGE
        holding(node, "h-0123")
        assertEquals(NoticeRunResult.Told(0), run(signedIn(), node))
        on = NoticeKind.entries.toSet()
        assertEquals(NoticeRunResult.Told(0), run(signedIn(), node))
        holding(node, "h-0123", "h-0124")
        assertEquals(NoticeRunResult.Told(1), run(signedIn(), node))
    }

    @Test fun aHeldChangeOfAnOrgTheAccountDoesNotListIsNamedByTheOrgsId() {
        home.write(address.origin)
        val node = FakeNode()
        run(signedIn(), node)
        node.snapshot = node.snapshot.copy(me = node.snapshot.me.copy(orgs = emptyList(), rootChanges = listOf(RootChange("h-0123", "beta", "addMember", "w", "2026-12-22T00:00:00Z"))), teams = emptyList())
        run(signedIn(), node)
        assertEquals(listOf("beta"), posted.single().map { (it as Notice.HeldChange).orgLabel })
    }

    @Test fun aNodeThatHidesTitlesNamesNoOrgOfAHeldChange() {
        home.write(address.origin)
        val node = FakeNode().apply { snapshot = snapshot.copy(me = snapshot.me.copy(hidesTitles = true)) }
        run(signedIn(), node)
        holding(node, "h-0123")
        run(signedIn(), node)
        assertEquals("A change waits for the root key’s signature", NoticeWords.forLanguage("en").title(posted.single().single()))
    }

    @Test fun aKindThatIsTurnedOffMakesNoNoticeAndDoesNotComeBackWhenItIsTurnedOn() {
        home.write(address.origin)
        val node = FakeNode()
        run(signedIn(), node)
        on = NoticeKind.entries.toSet() - NoticeKind.DEVICE
        node.devices = DeviceList(listOf(OrgDevices("acme", emptyList())), listOf(DeviceRequest("key", "d-9", "123456", "Pixel", "hardware")))
        assertEquals(NoticeRunResult.Told(0), run(signedIn(), node))
        on = NoticeKind.entries.toSet()
        assertEquals(NoticeRunResult.Told(0), run(signedIn(), node))
        assertTrue(posted.isEmpty())
    }

    @Test fun aReplyIsToldWithoutAnyWordOfIt() {
        home.write(address.origin)
        val secret = "the words of the reply"
        val talking = Talking(FakeNode(), listOf(agent(0)))
        run(signedIn(), talking)
        talking.agents = listOf(agent(1, text = secret))
        assertEquals(NoticeRunResult.Told(1), run(signedIn(), talking))
        val notice = posted.single().single()
        assertEquals(Notice.Reply("reply/acme/app/coder", "Coder", NoticeTarget.Conversation("acme", "app", "coder")), notice)
        val words = NoticeWords.forLanguage("en")
        assertFalse(listOf(notice.toString(), words.title(notice), words.body(notice).orEmpty(), told.read().toString()).any { secret in it })
    }

    private fun saying(teamNodes: List<TeamNodeNotice>?, isGuest: Boolean = false) =
        FakeNode().apply { snapshot = snapshot().let { it.copy(me = it.me.copy(teamNodes = teamNodes, isGuest = isGuest)) } }

    private val silent = TeamNodeNotice("acme", "0123456789abcdef", "2026-12-20T00:00:00Z", false, "app", "App", 1)

    @Test fun aSilentNodeIsToldOnceAndItsAnsweringOnce() {
        home.write(address.origin)
        run(signedIn(), saying(emptyList()))
        for (node in listOf(silent, silent, silent.copy(isBack = true), silent.copy(isBack = true))) run(signedIn(), saying(listOf(node)))
        assertEquals(listOf(false, true), posted.flatten().map { (it as Notice.TeamNode).isBack })
        assertEquals("The node of team App has not answered for 24 hours", NoticeWords.forLanguage("en").title(posted.first().single()))
    }

    @Test fun aGuestIsToldNothing() {
        home.write(address.origin)
        run(signedIn(), saying(emptyList()))
        assertEquals(NoticeRunResult.Stopped, run(signedIn(), saying(listOf(silent), isGuest = true)))
        assertTrue(posted.isEmpty())
    }

    @Test fun aSilentNodeIsNotToldWhileItsKindIsOffNorAfter() {
        home.write(address.origin)
        run(signedIn(), saying(emptyList()))
        on = NoticeKind.entries.toSet() - NoticeKind.TEAM_NODE
        run(signedIn(), saying(listOf(silent)))
        on = NoticeKind.entries.toSet()
        run(signedIn(), saying(listOf(silent)))
        assertTrue(posted.isEmpty())
    }

    @Test fun aReadThatCannotSeeTheRepliesKeepsWhatWasToldOfThem() {
        home.write(address.origin)
        val talking = Talking(FakeNode(), listOf(agent(2)))
        run(signedIn(), talking)
        run(signedIn(), FakeNode())
        assertEquals(mapOf("acme/app/coder" to 2L), told.read()?.replies)
    }

    @Test fun aNodeThatHidesTitlesGivesNoLabelAndNoTitle() {
        home.write(address.origin)
        val node = FakeNode().apply { snapshot = snapshot().let { it.copy(me = it.me.copy(hidesTitles = true)) } }
        run(signedIn(), node)
        told.write(Told("alice", emptySet(), emptySet(), emptyMap()))
        run(signedIn(), node)
        assertTrue(posted.single().all { it is Notice.Request && it.teamLabel == null && it.title == null })
    }
}
