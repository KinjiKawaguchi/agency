package agency.android.app.desk

import agency.android.app.*
import agency.android.app.admission.*
import agency.android.app.enrollment.*
import agency.android.app.talk.drafts.*
import agency.android.app.talk.outbox.*
import agency.android.app.talk.storage.HostTalkStorage
import agency.android.client.node.*
import agency.android.client.talk.ConversationKey
import java.io.File
import java.io.FileOutputStream
import java.nio.channels.FileChannel
import java.nio.file.StandardOpenOption
import kotlinx.coroutines.*
import kotlinx.coroutines.test.*
import org.junit.*
import org.junit.Assert.*
import org.junit.rules.TemporaryFolder

@OptIn(ExperimentalCoroutinesApi::class)
class TalkRetirementRecoveryCriteriaTest {
    @get:Rule val temporary = TemporaryFolder()
    private val dispatcher = StandardTestDispatcher()
    private val f = MessageStoreFixture()
    private val draft = DraftScope(f.scope, ConversationKey("acme", "app", "worker-7"))
    private val other = f.scope.copy(origin = "https://other.example.test")
    private var failure = ""
    private var opens = 0
    private var forgets = 0
    private val directory get() = File(temporary.root, "retirements")
    private fun messages() = FileMessageStore(File(temporary.root, "messages"), syncDirectory = ::sync)
    private fun drafts() = FileMessageDraftStore(File(temporary.root, "drafts"), syncDirectory = ::sync)
    private val admission = object : Admission {
        override suspend fun open(address: NodeAddress): HomeNode { opens++; return FakeNode() }
        override suspend fun forget(address: NodeAddress) { forgets++; check(failure != "admission") }
    }
    @Before fun setup() { Dispatchers.setMain(dispatcher) }
    @After fun cleanup() { Dispatchers.resetMain() }

    @Test fun restartAfterAdmissionFailureStillFinishesBothStoresBeforeOpening() = runTest(dispatcher) {
        seed(); val old = host(); old.connect(f.scope.origin); advanceUntilIdle()
        failure = "admission"; old.disconnect(); advanceUntilIdle()
        failure = ""; val restarted = host(); restarted.connect(f.scope.origin); advanceUntilIdle()
        assertEmpty(); assertEquals(2, opens); assertEquals(f.scope.origin, restarted.state.value.address)
    }

    @Test fun restartAfterMessageFailureDoesNotForgetThePendingDiscard() = runTest(dispatcher) {
        seed(); val old = host(); old.connect(f.scope.origin); advanceUntilIdle()
        failure = "messages"; old.disconnect(); advanceUntilIdle()
        failure = ""; val restarted = host(); restarted.connect(f.scope.origin); advanceUntilIdle()
        assertEmpty(); assertEquals(2, opens)
    }

    @Test fun restartBetweenTheTwoStoresFinishesDraftsAndKeepsAnotherHome() = runTest(dispatcher) {
        seed(); seed(other)
        val old = host(); old.connect(f.scope.origin); advanceUntilIdle()
        failure = "drafts"; old.disconnect(); advanceUntilIdle()
        assertTrue(messages().read(f.scope).entries.isEmpty())
        assertEquals("unfinished", drafts().read(draft).text)
        failure = ""; val restarted = host(); restarted.connect(other.origin); advanceUntilIdle()
        assertEmpty()
        assertEquals(1, messages().read(other).entries.size)
        assertEquals("unfinished", drafts().read(draft.copy(owner = other)).text)
        assertEquals(other.origin, restarted.state.value.address)
    }

    @Test fun failedRecoveryAfterRestartBlocksAdmissionAndCanBeRetried() = runTest(dispatcher) {
        seed(); val old = host(); old.connect(f.scope.origin); advanceUntilIdle()
        failure = "drafts"; old.disconnect(); advanceUntilIdle()
        val restarted = host(); restarted.connect(f.scope.origin); advanceUntilIdle()
        assertEquals(1, opens); assertEquals(HostProblem.TALK_DISCARD, restarted.state.value.problem)
        failure = ""; restarted.connect(f.scope.origin); advanceUntilIdle()
        assertEmpty(); assertEquals(2, opens); assertNull(restarted.state.value.problem)
    }

    @Test fun unreadableRetirementRecordDoesNotMeanThereIsNothingToDiscard() = runTest(dispatcher) {
        directory.mkdirs(); File(directory, "broken.pending").writeText("broken")
        val restarted = host(); restarted.connect(f.scope.origin); advanceUntilIdle()
        assertEquals(0, opens); assertEquals(HostProblem.TALK_DISCARD, restarted.state.value.problem)
        assertTrue(File(directory, "broken.pending").exists())
    }

    @Test fun markerWriteFailureDoesNotRemoveCredentialsOrEitherStore() = runTest(dispatcher) {
        seed(); val old = host(); old.connect(f.scope.origin); advanceUntilIdle()
        failure = "journal"; old.disconnect(); advanceUntilIdle()
        assertEquals(0, forgets)
        assertEquals(1, messages().read(f.scope).entries.size)
        assertEquals("unfinished", drafts().read(draft).text)
        assertEquals(HostProblem.TALK_DISCARD, old.state.value.problem)
    }

    @Test fun finishedDiscardDoesNotDeleteNewContentOnTheNextRestart() = runTest(dispatcher) {
        seed(); val old = host(); old.connect(f.scope.origin); advanceUntilIdle()
        old.disconnect(); advanceUntilIdle(); assertEmpty()
        seed(); val restarted = host(); restarted.connect(f.scope.origin); advanceUntilIdle()
        assertEquals(1, messages().read(f.scope).entries.size)
        assertEquals("unfinished", drafts().read(draft).text)
    }

    private fun seed(scope: KeyScope = f.scope) {
        messages().let { requireNotNull(it.write(it.read(scope), listOf(f.entry(account = scope.account)))) }
        drafts().let { requireNotNull(it.write(it.read(draft.copy(owner = scope)), "unfinished")) }
    }
    private fun assertEmpty() {
        assertTrue(messages().read(f.scope).entries.isEmpty())
        assertEquals("", drafts().read(draft).text)
    }
    private fun host(): HostModel {
        val messages = object : MessageStore by messages() {
            override fun removeHome(origin: String) { check(failure != "messages"); messages().removeHome(origin) }
        }
        val drafts = object : MessageDraftStore by drafts() {
            override fun removeHome(origin: String) { check(failure != "drafts"); drafts().removeHome(origin) }
        }
        return HostModel(admission, Enrollment(FakeKeys()), dispatcher,
            talkStorage = storage(messages, drafts))
    }

    // Allows the criteria to reproduce the missing recovery on the parent commit.
    private fun storage(messages: MessageStore, drafts: MessageDraftStore): HostTalkStorage {
        val constructor = HostTalkStorage::class.java.declaredConstructors.single { !it.isSynthetic }
        if (constructor.parameterCount == 2) return constructor.newInstance(messages, drafts) as HostTalkStorage
        val type = Class.forName("agency.android.app.talk.storage.FileTalkRetirements")
        val journal = type.declaredConstructors.single { !it.isSynthetic }.newInstance(directory,
            { stream: FileOutputStream -> check(failure != "journal"); stream.fd.sync() },
            { file: File -> sync(file) })
        return constructor.newInstance(messages, drafts, journal) as HostTalkStorage
    }
    private fun sync(directory: File) {
        FileChannel.open(directory.toPath(), StandardOpenOption.READ).use { it.force(true) }
    }
}
