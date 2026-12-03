package agency.android.app.talk.drafts

import agency.android.app.enrollment.KeyScope
import agency.android.client.talk.ConversationKey
import java.io.File
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

@org.junit.Ignore("#1857")
class MessageDraftRecoveryTest {
    @get:Rule val temporary = TemporaryFolder()
    private val directory get() = File(temporary.root, "drafts")
    private val scope = DraftScope(KeyScope("https://example.test", "alice"), ConversationKey("acme", "app", "builder"))
    private fun store() = FileMessageDraftStore(directory, syncDirectory = {})
    private fun corrupt(): Pair<File, DraftReplacement> {
        val saved = store()
        saved.write(saved.read(scope), "private draft")
        val file = directory.listFiles()!!.single { it.extension == "json" }
        file.writeText("unreadable private draft")
        val failure = assertThrows(DraftUnreadable::class.java) { store().read(scope) }
        return file to failure.replacement
    }

    @Test fun unreadableValueStaysUntilAnExplicitReplacementAndOtherConversationsSurvive() {
        val (file, ticket) = corrupt()
        val other = scope.copy(conversation = scope.conversation.copy(talkWith = "other"))
        store().write(store().read(other), "other draft")
        assertThrows(DraftUnreadable::class.java) { store().read(scope) }
        assertEquals("unreadable private draft", file.readText())
        assertEquals("DraftReplacement", ticket.toString())
        assertEquals("new draft", store().replaceUnreadable(ticket, "new draft")!!.text)
        assertEquals("new draft", store().read(scope).text)
        assertEquals("other draft", store().read(other).text)
    }

    @Test fun noStoredValueIsAnOrdinaryEmptyRead() {
        assertEquals("", store().read(scope).text)
        assertTrue(directory.listFiles()!!.none { it.extension == "json" })
    }

    @Test fun recoveryCannotOverwriteASuccessfulWriteOrResurrectADisconnectedHome() {
        val (_, ticket) = corrupt()
        assertNotNull(store().replaceUnreadable(ticket, "first edit"))
        assertNull(store().replaceUnreadable(ticket, "late edit"))
        assertEquals("first edit", store().read(scope).text)
        store().removeHome(scope.owner.origin)
        assertNull(store().replaceUnreadable(ticket, "after disconnect"))
        assertEquals("", store().read(scope).text)
    }

    @Test fun failedReplacementPreservesTheUnreadableStoredValue() {
        val (file, ticket) = corrupt()
        val broken = FileMessageDraftStore(directory, { error("private details") }, {})
        assertThrows(DraftUnavailable::class.java) { broken.replaceUnreadable(ticket, "new") }
        assertEquals("unreadable private draft", file.readText())
        assertThrows(DraftUnreadable::class.java) { store().read(scope) }
    }

    @Test fun aCrashAfterTheRetirementMarkerCannotRestoreOldDrafts() {
        val (file, ticket) = corrupt()
        val interrupted = FileMessageDraftStore(directory, syncDirectory = { error("interrupted after rename") })
        assertThrows(DraftUnavailable::class.java) { interrupted.removeHome(scope.owner.origin) }
        assertTrue(file.exists())
        assertEquals("", store().read(scope).text)
        assertFalse(file.exists())
        assertNull(store().replaceUnreadable(ticket, "late"))
    }

    @Test fun anUnreadableMarkerIsNotEvidenceOfAStoredDraftAndIsNotReplacedOnRead() {
        store().read(scope)
        val marker = directory.listFiles()!!.single { it.extension == "generation" }
        marker.writeText("invalid generation")
        val failure = assertThrows(DraftUnavailable::class.java) { store().read(scope) }
        assertFalse(failure is DraftUnreadable)
        assertEquals("invalid generation", marker.readText())
    }
}
