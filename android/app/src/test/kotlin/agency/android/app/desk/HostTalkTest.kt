package agency.android.app.desk

import agency.android.app.*
import agency.android.app.admission.*
import agency.android.app.enrollment.*
import agency.android.client.talk.*
import kotlinx.coroutines.*
import kotlinx.coroutines.test.*
import org.junit.Assert.*
import org.junit.Test
import kotlin.coroutines.*

@OptIn(ExperimentalCoroutinesApi::class)
class HostTalkTest {
    @Test fun `navigation notifies synchronously even when the same conversation is selected again`() = runTest {
        TalkTestNode().use { node ->
            val host = HostTalk(this, StandardTestDispatcher(testScheduler))
            host.open { node.client() }; advanceUntilIdle()
            val key = ConversationKey("acme", "app", "alice")
            host.select(key)
            var seen = emptyList<ConversationKey?>()
            val remove = host.onNavigation { seen = seen + host.state.value.selected }
            host.select(null); host.select(key); host.hide()
            assertEquals(listOf(key, null, key), seen)
            remove(); host.reset()
            assertEquals(3, seen.size)
        }
    }

    @Test fun `hide reset and denial drop client selection and late replies`() = runTest {
        TalkTestNode().use { node ->
            val client = node.client()
            val host = HostTalk(this, StandardTestDispatcher(testScheduler))
            var pending: Continuation<Conversations>? = null
            host.open { suspendCoroutine { pending = it } }; runCurrent()
            assertEquals(agency.android.client.reading.Reading.Loading, host.state.value.session)
            host.hide(); pending!!.resume(client); runCurrent()
            assertFalse(host.state.value.visible); assertNull(host.state.value.client)
            host.open { client }; advanceUntilIdle()
            host.select(ConversationKey("acme", "app", "alice")); assertNotNull(host.state.value.selected)
            host.deny(); host.open { error("must not open") }; runCurrent()
            assertTrue(host.state.value.denied); assertNull(host.state.value.client); assertNull(host.state.value.selected)
            host.hide(); assertTrue(host.state.value.denied)
            host.reset(); host.open { client }; advanceUntilIdle()
            assertSame(client, host.state.value.client)
        }
    }

    @Test fun `no conversations stand in while they are being opened or after the read failed`() = runTest {
        TalkTestNode().use { node ->
            val host = HostTalk(this, StandardTestDispatcher(testScheduler))
            var pending: Continuation<Conversations>? = null
            host.open { suspendCoroutine { pending = it } }; runCurrent()
            assertEquals(agency.android.client.reading.Reading.Loading, host.state.value.session)
            assertNull("no list while it is being opened", host.state.value.client)
            assertNull(host.state.value.problem)
            pending!!.resumeWithException(IllegalStateException("private diagnostic")); runCurrent()
            assertTrue(host.state.value.session is agency.android.client.reading.Reading.Unreadable)
            assertNull("no list after a failed read", host.state.value.client)
            assertEquals(HostProblem.CONNECTION, host.state.value.problem)
            assertFalse("no exception text is kept", host.state.value.toString().contains("private diagnostic"))
            val client = node.client()
            host.open { client }; advanceUntilIdle()
            assertSame(client, host.state.value.client); assertNull(host.state.value.problem)
        }
    }

    @Test fun `talk opened on a conversation selects it only once the conversations are open`() = runTest {
        TalkTestNode().use { node ->
            val host = HostTalk(this, StandardTestDispatcher(testScheduler))
            val key = ConversationKey("acme", "app", "alice")
            var pending: Continuation<Conversations>? = null
            host.open(key) { suspendCoroutine { pending = it } }; runCurrent()
            assertNull("nothing is selected while the conversations are opened", host.state.value.selected)
            pending!!.resume(node.client()); runCurrent()
            assertEquals(key, host.state.value.selected)
            host.open(key) { error("unreachable") }; advanceUntilIdle()
            assertNull("a failed open selects nothing", host.state.value.selected)
        }
    }

    @Test fun `guest clients are hidden and account changes call the host boundary`() = runTest {
        TalkTestNode().use { node ->
            var changed = 0
            val host = HostTalk(this, StandardTestDispatcher(testScheduler)) { changed++ }
            node.guest = true; host.open { node.client() }; advanceUntilIdle()
            assertTrue(host.state.value.denied); assertNull(host.state.value.client)
            host.reset(); host.open { throw AccountChanged() }; advanceUntilIdle()
            assertEquals(1, changed); assertFalse(host.state.value.visible)
        }
    }

    @Test fun `host offers talk only to its owner and clears it on account change and disconnect`() = runTest {
        val dispatcher = StandardTestDispatcher(testScheduler)
        Dispatchers.setMain(dispatcher)
        TalkTestNode().use { server ->
            val fake = FakeNode(); var calls = 0
            val node = object : HomeNode by fake, ConversationHomeNode {
                override fun conversations(): ConversationClient { calls++; return server.client() }
            }
            val model = HostModel(Admission { node }, Enrollment(FakeKeys()), dispatcher)
            try {
                fake.snapshot = fake.snapshot.copy(me = fake.snapshot.me.copy(isGuest = true))
                model.connect("http://127.0.0.1:4700"); advanceUntilIdle()
                assertFalse(model.state.value.canTalk); model.openTalk(); advanceUntilIdle(); assertEquals(0, calls)
                assertNull("a guest gets no talk links", model.organizationTalk())
                model.disconnect(); advanceUntilIdle()
                fake.snapshot = fake.snapshot.copy(me = fake.snapshot.me.copy(isGuest = false))
                model.connect("http://127.0.0.1:4700"); advanceUntilIdle()
                assertTrue(model.state.value.canTalk); model.openTalk(); advanceUntilIdle(); assertEquals(1, calls)
                assertNotNull("an owner who can talk gets the talk links", model.organizationTalk())
                assertNotNull(model.talk.state.value.client)
                fake.snapshot = fake.snapshot.copy(me = fake.snapshot.me.copy(account = fake.snapshot.me.account.copy(id = "bob")))
                model.talk.hide(); model.openTalk(); advanceUntilIdle()
                assertEquals(HostProblem.ACCOUNT_CHANGED, model.state.value.problem)
                assertNull(model.state.value.address); assertNull(model.talk.state.value.client); assertEquals(1, calls)
                model.disconnect(); advanceUntilIdle(); assertFalse(model.talk.state.value.visible)
            } finally { model.disconnect(); advanceUntilIdle(); Dispatchers.resetMain() }
        }
    }
}
