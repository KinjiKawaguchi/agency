package agency.android.app.talk.host

import agency.android.app.*
import agency.android.app.admission.*
import agency.android.app.desk.HostModel
import agency.android.app.enrollment.*
import agency.android.app.signing.SigningFixture
import agency.android.app.talk.drafts.*
import agency.android.app.talk.outbox.*
import agency.android.app.talk.signing.MessageAuthentication
import agency.android.app.talk.storage.*
import agency.android.client.node.NodeAddress
import agency.android.client.pairing.*
import agency.android.client.reading.Reading
import agency.android.client.talk.*
import java.io.File
import java.time.Clock
import java.time.Instant
import java.time.ZoneOffset
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlinx.coroutines.*
import kotlinx.coroutines.test.*
import org.junit.*
import org.junit.Assert.*
import org.junit.rules.TemporaryFolder

@OptIn(ExperimentalCoroutinesApi::class)
class HostMessageShutdownTest {
    @get:Rule val temporary = TemporaryFolder()
    private val dispatcher = StandardTestDispatcher()
    @Before fun main() { Dispatchers.setMain(dispatcher) }
    @After fun reset() { Dispatchers.resetMain() }

    @Test fun disconnectJoinsABlockingDraftWriteBeforeRetiringEveryStore() = runTest(dispatcher) {
        val signing = SigningFixture()
        val key = ConversationKey("acme", "app", "worker-7")
        val keys = FakeKeys().apply { existing = PairingIdentity(signing.publicKey, "local", "code") }
        val fake = FakeNode().apply {
            now = Instant.parse("2026-12-04T00:00:00Z")
            devices = DeviceList(listOf(OrgDevices("acme", listOf(Device("approved-android", signing.publicKey, "Android")))), emptyList())
        }
        val node = object : HomeNode by fake, ConversationHomeNode { override fun conversations() = ShutdownConversations() }
        val messages = FileMessageStore(File(temporary.root, "messages"), syncDirectory = {})
        val drafts = FileMessageDraftStore(File(temporary.root, "drafts"), syncDirectory = {})
        val entered = CountDownLatch(1)
        val release = CountDownLatch(1)
        var completed = false
        var forgot = false
        val storage = HostTalkStorage(messages, object : MessageDraftStore by drafts {
            override fun write(previous: DraftSnapshot, text: String): DraftSnapshot? {
                entered.countDown()
                check(release.await(5, TimeUnit.SECONDS))
                return drafts.write(previous, text).also { completed = true }
            }
        }, FileTalkRetirements(File(temporary.root, "retired"), syncDirectory = {}))
        val factory = HostMessageFactory(keys, signing.keys, MessageAuthentication { signature, _ -> signature },
            Clock.fixed(fake.now, ZoneOffset.UTC), Dispatchers.IO)
        val admission = object : Admission {
            override suspend fun open(address: NodeAddress) = node
            override suspend fun forget(address: NodeAddress) { assertTrue(completed); forgot = true }
        }
        val model = HostModel(admission, Enrollment(keys), Dispatchers.IO, talkStorage = storage, messages = factory)
        try {
            model.connect(signing.context.scope.origin)
            await { model.state.value.messages?.state?.value is Reading.Complete }
            val host = model.state.value.messages!!
            val editor = host.editor(key, "Worker")
            await { editor.state.value.durableRevision != null }
            editor.edit("must not return after disconnect")
            withContext(Dispatchers.IO) { assertTrue(entered.await(5, TimeUnit.SECONDS)) }
            model.disconnect(); runCurrent()
            assertFalse(forgot); assertTrue(model.state.value.disconnecting)
            release.countDown()
            await { !model.state.value.disconnecting }
            assertTrue(forgot); assertTrue(messages.read(signing.context.scope).entries.isEmpty())
            assertEquals("", drafts.read(DraftScope(signing.context.scope, key)).text)
            editor.edit("late")
            runCurrent()
            assertEquals("", drafts.read(DraftScope(signing.context.scope, key)).text)
        } finally { release.countDown(); model.disconnect(); runCurrent() }
    }

    @Test fun disconnectJoinsAClosingAuthenticationCallbackBeforeRetirement() = runTest(dispatcher) {
        val signing = SigningFixture()
        val keys = FakeKeys().apply { existing = PairingIdentity(signing.publicKey, "local", "code") }
        val fake = FakeNode().apply {
            devices = DeviceList(listOf(OrgDevices("acme", listOf(Device("approved-android", signing.publicKey, "Android")))), emptyList())
        }
        val node = object : HomeNode by fake, ConversationHomeNode { override fun conversations() = ShutdownConversations() }
        val messages = FileMessageStore(File(temporary.root, "messages"), syncDirectory = {})
        val drafts = FileMessageDraftStore(File(temporary.root, "drafts"), syncDirectory = {})
        val storage = HostTalkStorage(messages, drafts, FileTalkRetirements(File(temporary.root, "retired"), syncDirectory = {}))
        val release = CompletableDeferred<Unit>()
        var prompting = false
        var forgot = false
        val factory = HostMessageFactory(keys, signing.keys, MessageAuthentication { signature, _ ->
            withContext(NonCancellable) { prompting = true; release.await(); prompting = false }
            signature
        }, Clock.fixed(fake.now, ZoneOffset.UTC), dispatcher)
        val admission = object : Admission {
            override suspend fun open(address: NodeAddress) = node
            override suspend fun forget(address: NodeAddress) { forgot = true }
        }
        val model = HostModel(admission, Enrollment(keys), dispatcher, talkStorage = storage, messages = factory)
        try {
            model.connect(signing.context.scope.origin); runCurrent()
            val host = model.state.value.messages!!
            val key = ConversationKey("acme", "app", "worker-7")
            val editor = host.editor(key, "Worker"); runCurrent(); editor.edit("message"); runCurrent()
            host.submit(key); runCurrent(); assertTrue(prompting)
            model.disconnect(); runCurrent()
            assertFalse(forgot); assertTrue(model.state.value.disconnecting)
            release.complete(Unit); runCurrent()
            assertFalse(prompting); assertTrue(forgot)
            assertFalse(model.state.value.disconnecting)
            assertTrue(messages.read(signing.context.scope).entries.isEmpty())
            assertEquals("", drafts.read(DraftScope(signing.context.scope, key)).text)
        } finally { release.complete(Unit); model.disconnect(); runCurrent() }
    }

    private suspend fun await(done: () -> Boolean) = withContext(Dispatchers.IO) {
        withTimeout(5_000) { while (!done()) delay(5) }
    }
}

private class ShutdownConversations : Conversations {
    override val account = "alice"
    override val isGuest = false
    override val available = true
    override val canSearch = true
    override val canMarkRead = true
    override fun list() = ConversationList(emptyList(), emptyList())
    override fun search(query: String) = list()
    override fun conversation(key: ConversationKey) = Conversation(key.org, key.team, "App", key.talkWith, "Worker", false, emptyList())
    override fun markRead(key: ConversationKey, through: String) = ReadMarked(0)
    override fun send(submission: SignedMessageSubmission) = MessageSendResult.Accepted
}
