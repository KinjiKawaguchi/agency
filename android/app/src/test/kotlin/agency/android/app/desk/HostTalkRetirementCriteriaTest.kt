package agency.android.app.desk

import agency.android.app.*
import agency.android.app.admission.*
import agency.android.app.enrollment.*
import agency.android.app.talk.drafts.*
import agency.android.app.talk.outbox.*
import agency.android.app.talk.storage.HostTalkStorage
import agency.android.app.talk.storage.FileTalkRetirements
import agency.android.client.node.*
import agency.android.client.talk.ConversationKey
import java.io.File
import java.nio.channels.FileChannel
import java.nio.file.StandardOpenOption
import kotlinx.coroutines.*
import kotlinx.coroutines.test.*
import org.junit.*
import org.junit.Assert.*
import org.junit.rules.TemporaryFolder

@OptIn(ExperimentalCoroutinesApi::class)
class HostTalkRetirementCriteriaTest {
    @get:Rule val temporary = TemporaryFolder()
    private val dispatcher = StandardTestDispatcher()
    private val f = MessageStoreFixture()
    private val node = FakeNode()
    private var opens = 0
    private var unavailable = false
    private var failRemove = false
    private val admission = object : Admission {
        override suspend fun open(address: NodeAddress): HomeNode {
            opens++
            if (unavailable) throw AdmissionUnavailable()
            return node
        }
    }
    private val messageDir get() = File(temporary.root, "messages")
    private val draftDir get() = File(temporary.root, "drafts")
    private fun messages() = FileMessageStore(messageDir, syncDirectory = ::sync)
    private fun drafts() = FileMessageDraftStore(draftDir, syncDirectory = ::sync)
    private val draft get() = DraftScope(f.scope, ConversationKey("acme", "app", "worker-7"))
    private var model: HostModel? = null
    private fun host(): HostModel {
        val store = object : MessageStore by messages() {
            override fun removeHome(origin: String) {
                if (failRemove) throw MessageStoreUnavailable()
                messages().removeHome(origin)
            }
        }
        return HostModel(admission, Enrollment(FakeKeys()), dispatcher,
            talkStorage = HostTalkStorage(store, drafts(),
                FileTalkRetirements(File(temporary.root, "retirements"), syncDirectory = ::sync))).also { model = it; it.connect(f.scope.origin) }
    }
    private fun keep(scope: KeyScope = f.scope) = messages().let {
        requireNotNull(it.write(it.read(scope), listOf(f.entry(account = scope.account))))
    }
    private fun writeDraft(text: String, scope: DraftScope = draft) = drafts().let {
        requireNotNull(it.write(it.read(scope), text))
    }
    private fun prompt(host: HostModel) = (host.departure.state.value as DisconnectPrompt.Confirm).snapshot
    @Before fun setup() { Dispatchers.setMain(dispatcher) }
    @After fun cleanup() { model?.disconnect(); dispatcher.scheduler.advanceUntilIdle(); Dispatchers.resetMain() }

    @Test fun countsAllAccountsOfThisHomeAndCancelKeepsTheirFiles() = runTest(dispatcher) {
        keep(); keep(f.scope.copy(account = "bob"))
        writeDraft("first"); writeDraft("second", draft.copy(owner = f.scope.copy(account = "bob")))
        keep(f.scope.copy(origin = "https://other.example.test"))
        val host = host(); advanceUntilIdle()
        host.departure.request(); advanceUntilIdle()
        assertEquals(2, prompt(host).messageCount)
        assertEquals(2, prompt(host).draftIds?.size)
        host.departure.cancel()
        assertEquals(1, messages().read(f.scope).entries.size)
        assertEquals(1, messages().read(f.scope.copy(account = "bob")).entries.size)
        assertEquals("first", drafts().read(draft).text)
        assertEquals(f.scope.origin, host.state.value.address)
    }

    @Test fun disconnectRemovesSignedMessagesAndDraftsOnDiskAndRejectsLateWriters() = runTest(dispatcher) {
        val ticket = keep(); val draftTicket = writeDraft("private unfinished text")
        keep(f.scope.copy(account = "bob"))
        writeDraft("other account", draft.copy(owner = f.scope.copy(account = "bob")))
        val other = f.scope.copy(origin = "https://other.example.test")
        keep(other); writeDraft("other home", draft.copy(owner = other))
        val host = host(); advanceUntilIdle()
        host.departure.request(); advanceUntilIdle(); host.departure.confirm(); advanceUntilIdle()
        assertNull(host.state.value.address)
        // Read physical files before reopening can complete any cleanup.
        assertEquals(1, messageDir.listFiles()!!.count { it.extension == "json" })
        assertEquals(1, draftDir.listFiles()!!.count { it.extension == "json" })
        assertTrue(messages().read(f.scope).entries.isEmpty())
        assertTrue(messages().read(f.scope.copy(account = "bob")).entries.isEmpty())
        assertEquals("", drafts().read(draft).text)
        assertNull(messages().write(ticket, ticket.entries))
        assertNull(drafts().write(draftTicket, "late"))
        assertEquals(1, messages().read(other).entries.size)
        assertEquals("other home", drafts().read(draft.copy(owner = other)).text)
    }

    @Test fun unreadableMessagesAreUnknownAndCanStillBeDiscarded() = runTest(dispatcher) {
        keep(); writeDraft("draft")
        messageDir.listFiles()!!.single { it.extension == "json" }.writeText("broken")
        val host = host(); advanceUntilIdle()
        host.departure.request(); advanceUntilIdle()
        assertNull(prompt(host).messageIds)
        assertEquals(1, prompt(host).draftIds?.size)
        host.departure.confirm(); advanceUntilIdle()
        assertNull(host.state.value.address)
        assertFalse(messageDir.listFiles()!!.any { it.extension == "json" })
    }

    @Test fun unreadableDraftsAreUnknownWithoutHidingTheMessageCount() = runTest(dispatcher) {
        keep(); writeDraft("draft")
        draftDir.listFiles()!!.single { it.extension == "json" }.writeText("broken")
        val host = host(); advanceUntilIdle()
        host.departure.request(); advanceUntilIdle()
        assertEquals(1, prompt(host).messageCount)
        assertNull(prompt(host).draftIds)
        host.departure.confirm(); advanceUntilIdle()
        assertFalse(draftDir.listFiles()!!.any { it.extension == "json" })
    }

    @Test fun changedDraftAtTheSameCountRequiresFreshConfirmation() = runTest(dispatcher) {
        keep(); writeDraft("first")
        val host = host(); advanceUntilIdle()
        host.departure.request(); advanceUntilIdle()
        val first = prompt(host)
        writeDraft("edited")
        host.departure.confirm(); advanceUntilIdle()
        assertEquals(f.scope.origin, host.state.value.address)
        assertEquals(first.draftIds, prompt(host).draftIds)
        assertNotEquals(first.revision, prompt(host).revision)
        host.departure.confirm(); advanceUntilIdle()
        assertNull(host.state.value.address)
    }

    @Test fun changedMessageAtTheSameCountRequiresFreshConfirmation() = runTest(dispatcher) {
        val ticket = keep()
        val host = host(); advanceUntilIdle()
        host.departure.request(); advanceUntilIdle()
        val first = prompt(host)
        requireNotNull(messages().write(ticket, listOf(f.entry(id = "1123456789abcdef0123456789abcdef"))))
        host.departure.confirm(); advanceUntilIdle()
        assertEquals(f.scope.origin, host.state.value.address)
        assertNotEquals(first.messageIds, prompt(host).messageIds)
    }

    @Test fun failedAdmissionStillInspectsAndRetiresBothStores() = runTest(dispatcher) {
        keep(); writeDraft("draft"); unavailable = true
        val host = host(); advanceUntilIdle()
        host.departure.request(); advanceUntilIdle()
        assertEquals(1, prompt(host).messageCount)
        assertEquals(1, prompt(host).draftIds?.size)
        host.departure.confirm(); advanceUntilIdle()
        assertTrue(messages().read(f.scope).entries.isEmpty())
        assertEquals("", drafts().read(draft).text)
    }

    @Test fun expiredSignInKeepsTalkStorageAndOffersNoDiscardOnItsOwn() = runTest(dispatcher) {
        keep(); writeDraft("draft")
        val host = host(); advanceUntilIdle()
        node.onInbox = { throw NodeFailure(Failure.NOT_ADMITTED) }
        unavailable = true
        host.refresh(); advanceUntilIdle()
        assertNull(host.departure.state.value)
        assertEquals(1, messages().read(f.scope).entries.size)
        assertEquals("draft", drafts().read(draft).text)
    }

    @Test fun failedRetirementBlocksTheNextAdmissionUntilItSucceeds() = runTest(dispatcher) {
        keep(); writeDraft("draft")
        val host = host(); advanceUntilIdle()
        failRemove = true
        host.disconnect(); advanceUntilIdle()
        host.connect(f.scope.origin); advanceUntilIdle()
        assertEquals(1, opens)
        assertNotNull(host.state.value.problem)
        failRemove = false
        host.connect(f.scope.origin); advanceUntilIdle()
        assertEquals(2, opens)
        assertTrue(messages().read(f.scope).entries.isEmpty())
        assertEquals("", drafts().read(draft).text)
    }

    @Test fun emptyTombstonesDoNotInventLosses() = runTest(dispatcher) {
        val ticket = keep(); requireNotNull(messages().write(ticket, emptyList()))
        writeDraft("")
        val host = host(); advanceUntilIdle()
        host.departure.request(); advanceUntilIdle()
        assertNull(host.departure.state.value)
        assertNull(host.state.value.address)
    }

    private fun sync(directory: File) {
        FileChannel.open(directory.toPath(), StandardOpenOption.READ).use { it.force(true) }
    }
}
