package agency.android.talk.composer

import agency.android.client.talk.ConversationKey
import org.junit.Assert.*
import org.junit.Test

class MessageCompositionTest {
    private val scope = MessageScope("https://example.test", "alice", ConversationKey("acme", "app", "builder"))
    private fun ready(text: String = "Hello") = MessageComposition(scope, "App builder",
        readiness = MessageReadiness.READY).edit(text)

    @Test fun `only ready valid text starts a frozen submission`() {
        for (readiness in MessageReadiness.entries.filter { it != MessageReadiness.READY }) {
            val state = ready().copy(readiness = readiness)
            assertFalse(state.canSubmit)
            assertNull(state.begin().submission)
        }
        for (text in listOf("", " \n\t", "a".repeat(4001), "a\u0000b", "\uD800")) {
            val state = ready(text)
            assertFalse(state.canSubmit)
            assertNull(state.begin().submission)
            assertEquals(text, state.draft)
        }
        val step = ready("  Hello\nworld\t ").begin()
        assertEquals(scope, step.submission?.scope)
        assertEquals("App builder", step.submission?.label)
        assertEquals("Hello\nworld", step.submission?.text)
        assertEquals("  Hello\nworld\t ", step.state.draft)
        assertFalse(step.state.canSubmit)
        assertNull(step.state.begin().submission)
    }

    @Test fun `signing leaves editing available and never clears a later edit`() {
        val step = ready().begin()
        val attempt = requireNotNull(step.submission)
        val edited = step.state.edit("Another message")
        assertEquals("Another message", edited.draft)
        assertEquals("Hello", attempt.text)
        assertFalse(edited.canSubmit)
        val completed = edited.complete(attempt, MessageCompletion.KEPT)
        assertEquals("Another message", completed.draft)
        assertTrue(completed.canSubmit)
        val restored = step.state.edit("Another message").edit("Hello")
        assertEquals("Hello", restored.complete(attempt, MessageCompletion.KEPT).draft)
    }

    @Test fun `only confirmed retention clears the submitted draft`() {
        val step = ready().begin()
        val attempt = requireNotNull(step.submission)
        val completed = step.state.complete(attempt, MessageCompletion.KEPT)
        assertEquals("", completed.draft)
        assertNull(completed.problem)
        for (result in MessageCompletion.entries.filter { it != MessageCompletion.KEPT }) {
            val failed = step.state.complete(attempt, result)
            assertEquals("Hello", failed.draft)
            assertNull(failed.submission)
            assertEquals(when (result) {
                MessageCompletion.CANCELLED -> null
                MessageCompletion.SIGNING_FAILED -> MessageProblem.SIGNING
                MessageCompletion.KEEPING_FAILED -> MessageProblem.KEEPING
                MessageCompletion.SIGN_IN -> MessageProblem.SIGN_IN
                else -> error("unexpected completion")
            }, failed.problem)
            if (result == MessageCompletion.SIGN_IN) assertFalse(failed.canSubmit)
        }
    }

    @Test fun `late completions cannot change another account conversation or attempt`() {
        val first = ready().begin()
        val attempt = requireNotNull(first.submission)
        for (other in listOf(scope.copy(home = "https://other.example.test"), scope.copy(account = "bob"),
            scope.copy(conversation = scope.conversation.copy(talkWith = "writer")))) {
            val state = ready("Other words").copy(scope = other)
            assertEquals(state, state.complete(attempt, MessageCompletion.KEPT))
            val pending = first.state.copy(scope = other)
            assertEquals(pending, pending.complete(attempt, MessageCompletion.KEPT))
        }
        val reopened = ready()
        assertEquals(reopened, reopened.complete(attempt, MessageCompletion.KEPT))
        val otherSession = first.state.copy(session = "another-session")
        assertEquals(otherSession, otherSession.complete(attempt, MessageCompletion.KEPT))
        val second = first.state.complete(attempt, MessageCompletion.CANCELLED).begin()
        assertNotEquals(attempt, second.submission)
        assertEquals(second.state, second.state.complete(attempt, MessageCompletion.KEPT))
        assertEquals(first.state, first.state.complete(attempt.copy(text = "Different"), MessageCompletion.KEPT))
    }

    @Test fun `counts and trim follow the web draft and preserve the signing input`() {
        for (count in listOf(3599, 3600, 4000, 4001)) {
            val draft = messageDraft("  ${"😀".repeat(count)} \n")
            assertEquals(count, draft.characters)
            assertEquals(count >= 3600, draft.showCount)
            assertEquals(if (count > 4000) MessageDraftProblem.TOO_LONG else null, draft.problem)
        }
        assertEquals("Hello", messageDraft("\uFEFF\u00A0Hello\u3000").text)
        assertEquals(MessageDraftProblem.HIDDEN, messageDraft("\u0085Hello").problem)
        assertEquals(MessageDraftProblem.HIDDEN, messageDraft("\u001CHello").problem)
        assertEquals(MessageDraftProblem.HIDDEN, messageDraft("a\rb").problem)
        assertEquals(MessageDraftProblem.HIDDEN, messageDraft("a\uD800b").problem)
        assertEquals("a\nb\tc", messageDraft("a\nb\tc").text)
    }
}
