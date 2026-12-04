package agency.android.app.talk.host

import agency.android.app.*
import agency.android.app.admission.*
import agency.android.app.enrollment.AccountChanged
import agency.android.app.signing.SigningFixture
import agency.android.app.talk.signing.*
import agency.android.client.pairing.*
import agency.android.client.talk.*
import agency.android.talk.composer.*
import java.time.Instant
import kotlinx.coroutines.*
import kotlinx.coroutines.test.*
import org.junit.Assert.*
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class NodeMessageHostCriteriaTest {
    private val signing = SigningFixture()
    private val key = ConversationKey("acme", "app", "worker-7")
    private val home = FakeNode().apply {
        now = Instant.parse("2026-12-04T00:00:00Z")
        devices = DeviceList(listOf(OrgDevices("acme", listOf(Device("approved-android", signing.publicKey, "Android app")))), emptyList())
    }
    private val keys = FakeKeys().apply { existing = PairingIdentity(signing.publicKey, "local-id", "pairing-code") }
    private var current = true
    private var changed = 0
    private var conversationKey = key
    private var prompts = emptyList<MessageConfirmation>()
    private var sent = emptyList<String>()
    private val client = object : Conversations {
        override val account = "alice"
        override val isGuest = false
        override val available = true
        override val canSearch = true
        override val canMarkRead = true
        override fun list() = ConversationList(emptyList(), emptyList())
        override fun search(query: String) = list()
        override fun conversation(key: ConversationKey) = Conversation(conversationKey.org, conversationKey.team, "App",
            conversationKey.talkWith, "Worker", false, emptyList())
        override fun markRead(key: ConversationKey, through: String) = ReadMarked(0)
        override fun send(submission: SignedMessageSubmission): MessageSendResult {
            sent = sent + submission.javaClass.getDeclaredField("body").let { it.isAccessible = true; it.get(submission) as String }
            return MessageSendResult.Accepted
        }
    }
    private val node = object : HomeNode by home, ConversationHomeNode {
        override fun conversations() = client
    }
    private fun submission() = MessageComposition(MessageScope(signing.context.scope.origin, "alice", key),
        "Display label", MessageReadiness.READY, "Frozen message").begin().submission!!
    private fun port(io: CoroutineDispatcher): MessageHostPort = Class.forName(
        "agency.android.app.talk.host.NodeMessageHostPort").declaredConstructors.single { !it.isSynthetic }
        .newInstance(node, signing.context.scope, keys, signing.keys, MessageAuthentication { signature, confirmation ->
            prompts = prompts + confirmation; signature
        }, io, { current }, { changed++ }) as MessageHostPort

    @Test fun verifiesScopeAndSignerThenPostsTheOriginalVerifiedDocument() = runTest {
        val port = port(StandardTestDispatcher(testScheduler))
        assertEquals(MessageReadiness.READY, port.refresh()["acme"])
        val kept = port.sign(submission())
        assertTrue(port.authorized(kept))
        assertEquals(MessageSendResult.Accepted, port.send(kept))
        assertEquals(listOf("{\"message\":" + kept.document + "}"), sent)
        assertEquals(MessageConfirmation("worker-7", "Frozen message", "acme", "app"), prompts.single())
        assertTrue(keys.created.isEmpty())
    }

    @Test fun removedSignerOrAKeyInAnotherOrgCannotSendARestoredMessage() = runTest {
        val port = port(StandardTestDispatcher(testScheduler))
        val kept = port.sign(submission())
        val original = home.devices
        home.devices = original.copy(orgs = original.orgs.map { it.copy(org = "other") })
        assertFalse(port.authorized(kept))
        home.devices = original.copy(orgs = original.orgs.map { it.copy(devices = it.devices.map { device -> device.copy(id = "other") }) })
        assertFalse(port.authorized(kept))
        home.devices = original.copy(orgs = original.orgs.map { it.copy(devices = it.devices.map { device ->
            device.copy(publicKey = SigningFixture().publicKey)
        }) })
        assertFalse(port.authorized(kept))
        val replacement = SigningFixture().publicKey
        keys.existing = PairingIdentity(replacement, "local-id", "pairing-code")
        home.devices = original.copy(orgs = original.orgs.map { it.copy(devices = it.devices.map { device ->
            device.copy(publicKey = replacement)
        }) })
        assertFalse(port.authorized(kept))
        assertTrue(sent.isEmpty())
    }

    @Test fun changedAccountGuestOrRecipientCannotPrompt() = runTest {
        val port = port(StandardTestDispatcher(testScheduler))
        val before = home.snapshot
        home.snapshot = before.copy(me = before.me.copy(account = before.me.account.copy(id = "bob")))
        try { port.sign(submission()); fail() } catch (_: AccountChanged) { }
        home.snapshot = before.copy(me = before.me.copy(isGuest = true))
        try { port.sign(submission()); fail() } catch (_: AccountChanged) { }
        home.snapshot = before; conversationKey = key.copy(talkWith = "worker-8")
        try { port.sign(submission()); fail() } catch (_: IllegalArgumentException) { }
        assertEquals(2, changed); assertTrue(prompts.isEmpty()); assertTrue(sent.isEmpty())
    }

    @Test fun aClosedSessionCannotSignOrSendEvenWithMatchingKeys() = runTest {
        val port = port(StandardTestDispatcher(testScheduler))
        val kept = port.sign(submission())
        current = false
        try { port.authorized(kept); fail() } catch (_: CancellationException) { }
        try { port.send(kept); fail() } catch (_: CancellationException) { }
        try { port.sign(submission()); fail() } catch (_: CancellationException) { }
        assertEquals(1, prompts.size); assertTrue(sent.isEmpty())
    }
}
