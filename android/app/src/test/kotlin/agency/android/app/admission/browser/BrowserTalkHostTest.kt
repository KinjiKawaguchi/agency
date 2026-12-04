package agency.android.app.admission.browser

import agency.android.app.*
import agency.android.app.admission.*
import agency.android.app.admission.credentials.*
import agency.android.app.desk.HostModel
import agency.android.app.enrollment.Enrollment
import agency.android.client.node.*
import agency.android.client.talk.Conversations
import kotlinx.coroutines.*
import kotlinx.coroutines.test.*
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
@OptIn(ExperimentalCoroutinesApi::class)
class BrowserTalkHostTest {
    @Test fun theBrowserAdmittedOwnerCanOpenTalkAndDisconnectInvalidatesTheViewHandle() = runTest {
        val dispatcher = StandardTestDispatcher(testScheduler)
        Dispatchers.setMain(dispatcher)
        val address = NodeAddress.parse("https://example.test")
        val store = MemoryCredentials().apply { write(KeptCredential(address, "alice", "fixture.token")) }
        val api = FakeConversations("worker")
        val node = object : HomeNode by FakeNode(), ConversationHomeNode {
            override fun conversations(): Conversations = api
        }
        val admission = BrowserAdmission(AppLinkPolicy("example.test") { true }, CredentialLifecycle(store),
            { error("The saved credential must be reused") }, { error("No browser is needed") },
            { _, _ -> node }, dispatcher, dispatcher)
        val model = HostModel(admission, Enrollment(FakeKeys()), dispatcher)
        try {
            model.connect(address.origin); advanceUntilIdle()
            assertTrue(model.state.value.canTalk)
            model.openTalk(); advanceUntilIdle()
            val handle = requireNotNull(model.talk.state.value.client)
            assertEquals("worker", handle.conversation(talkKey).label)
            model.disconnect(); advanceUntilIdle()
            assertFalse(model.talk.state.value.visible)
            assertNull(store.read(address))
            assertThrows(NodeFailure::class.java) { handle.list() }
        } finally { model.disconnect(); advanceUntilIdle(); Dispatchers.resetMain() }
    }
}
