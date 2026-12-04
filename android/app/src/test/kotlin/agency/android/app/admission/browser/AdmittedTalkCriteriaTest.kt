package agency.android.app.admission.browser

import agency.android.app.enrollment.AccountChanged
import agency.android.client.node.*
import agency.android.client.talk.*
import org.junit.Assert.*
import org.junit.Test

@org.junit.Ignore("#1857: admitted conversation routing")
class AdmittedTalkCriteriaTest {
    @Test fun everyOperationUsesTheRenewedDelegateAndPreservesItsArguments() {
        val f = AdmittedTalkFixture(); val api = f.open()
        assertEquals("alice", api.account)
        assertFalse(api.isGuest); assertTrue(api.available); assertTrue(api.canSearch); assertTrue(api.canMarkRead)
        assertTrue(f.first.calls.isEmpty())
        assertEquals("first", api.list().unavailable.single().org)
        val next = FakeConversations("next"); f.install(next)
        assertEquals("next", api.list().unavailable.single().org)
        assertEquals("next", api.search("some words").unavailable.single().org)
        assertEquals("next", api.conversation(talkKey).label)
        assertEquals(7L, api.markRead(talkKey, "entry-4").unread)
        val submission = talkSubmission()
        assertSame(MessageSendResult.Accepted, api.send(submission)); assertSame(submission, next.sent)
        assertEquals(listOf("list", "search:some words", "conversation:$talkKey", "mark:$talkKey:entry-4", "send"), next.calls)
        assertEquals(listOf("list"), f.first.calls)
    }

    @Test fun guestOrChangedAccountIsRejectedBeforeAnyConversationOperation() {
        for (guest in listOf(false, true)) {
            val f = AdmittedTalkFixture(); val api = f.open(); val next = FakeConversations("other")
            if (guest) next.isGuest = true else next.account = "bob"
            f.install(next)
            assertThrows(AccountChanged::class.java) { api.list() }
            assertTrue(next.calls.isEmpty()); assertTrue(f.active.needsSignIn()); assertNull(f.store.read(f.address))
        }
    }

    @Test fun disconnectedOrReplacedLeaseCannotUseAnOldHandle() {
        for (replace in listOf(false, true)) {
            val f = AdmittedTalkFixture(); val api = f.open()
            if (replace) f.lifecycle.begin(f.address) else f.lifecycle.forget(f.address)
            for (call in listOf<() -> Any>({ api.list() }, { api.search("query") }, { api.conversation(talkKey) },
                { api.markRead(talkKey, "entry") }, { api.send(talkSubmission()) })) {
                assertEquals(Failure.NOT_ADMITTED, assertThrows(NodeFailure::class.java) { call() }.reason)
            }
            assertTrue(f.first.calls.isEmpty())
        }
    }

    @Test fun repliesFromBeforeDisconnectOrRenewalCannotReachTheCaller() {
        for (replace in listOf(false, true)) {
            val f = AdmittedTalkFixture(); val api = f.open()
            f.first.before = { if (replace) f.install(FakeConversations("next")) else f.lifecycle.forget(f.address) }
            assertEquals(Failure.NOT_ADMITTED, assertThrows(NodeFailure::class.java) { api.list() }.reason)
            if (replace) assertEquals("next", api.list().unavailable.single().org)
        }
    }

    @Test fun signInRequiredExpiresTheCredentialButKeepsTheTypedOutcomeAndHandle() {
        val f = AdmittedTalkFixture(); val api = f.open()
        f.first.outcome = MessageSendResult.SignInRequired
        assertSame(MessageSendResult.SignInRequired, api.send(talkSubmission()))
        assertTrue(f.active.needsSignIn()); assertNull(f.store.read(f.address))
        assertThrows(NodeFailure::class.java) { api.list() }
        f.install(FakeConversations("next"))
        assertSame(MessageSendResult.Accepted, api.send(talkSubmission()))
    }

    @Test fun ordinaryMessageOutcomesDoNotExpireAdmission() {
        for (answer in listOf(MessageSendResult.Accepted, MessageSendResult.Retryable(5),
            MessageSendResult.Refused(403), MessageSendResult.Unexpected(401))) {
            val f = AdmittedTalkFixture(); val api = f.open(); f.first.outcome = answer
            assertSame(answer, api.send(talkSubmission()))
            assertFalse(f.active.needsSignIn()); assertNotNull(f.store.read(f.address))
        }
    }

    @Test fun accessRedirectOrUnauthorizedReadExpiresButDenialAndNotFoundStayQuiet() {
        for (status in listOf(302, 307, 401, 403, 404, 503)) {
            val f = AdmittedTalkFixture(); val api = f.open()
            f.first.before = { throw ConversationHttpFailure(status) }
            assertEquals(status, assertThrows(ConversationHttpFailure::class.java) { api.markRead(talkKey, "entry") }.status)
            assertEquals(status in 300..399 || status == 401, f.active.needsSignIn())
        }
    }

    @Test fun renewalWhileResolvingTheConversationClientCannotDispatchOldCredentials() {
        for (replace in listOf(false, true)) {
            val f = AdmittedTalkFixture(); val api = f.open()
            f.first.onResolve = { if (replace) f.install(FakeConversations("next")) else f.lifecycle.forget(f.address) }
            assertThrows(NodeFailure::class.java) { api.send(talkSubmission()) }
            assertTrue(f.first.calls.isEmpty())
            if (replace) assertEquals("next", api.list().unavailable.single().org)
        }
    }

    @Test fun lateTypedSignInOutcomeCannotExpireTheReplacement() {
        val f = AdmittedTalkFixture(); val api = f.open()
        f.first.before = { f.install(FakeConversations("next")) }
        f.first.outcome = MessageSendResult.SignInRequired
        assertThrows(NodeFailure::class.java) { api.send(talkSubmission()) }
        assertEquals("fixture.next", f.store.read(f.address)?.token)
        assertSame(MessageSendResult.Accepted, api.send(talkSubmission()))
    }

    @Test fun oldSignInFailuresCannotEraseANewCredential() {
        for (failure in listOf<Exception>(NodeFailure(Failure.NOT_ADMITTED), ConversationHttpFailure(401))) {
            val f = AdmittedTalkFixture(); val api = f.open()
            f.first.before = { f.install(FakeConversations("next")); throw failure }
            assertSame(failure, assertThrows(Exception::class.java) { api.list() })
            assertFalse(f.active.needsSignIn()); assertEquals("fixture.next", f.store.read(f.address)?.token)
            assertEquals("next", api.list().unavailable.single().org)
        }
    }
}
