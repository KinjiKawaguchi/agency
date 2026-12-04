package agency.android.app.talk.storage

import agency.android.app.talk.drafts.*
import agency.android.app.talk.outbox.*
import agency.android.client.talk.ConversationKey
import java.io.File
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class TalkHomeInspectionTest {
    @get:Rule val temporary = TemporaryFolder()
    private val f = MessageStoreFixture()
    private val messageDir get() = File(temporary.root, "messages")
    private val draftDir get() = File(temporary.root, "drafts")
    private val messages get() = FileMessageStore(messageDir, syncDirectory = {})
    private val drafts get() = FileMessageDraftStore(draftDir, syncDirectory = {})
    private val draft get() = DraftScope(f.scope, ConversationKey("acme", "app", "worker-7"))
    private fun seed() {
        requireNotNull(messages.write(messages.read(f.scope), listOf(f.entry())))
        requireNotNull(drafts.write(drafts.read(draft), "unfinished"))
    }
    private fun file(directory: File) = directory.listFiles()!!.single { it.extension == "json" }
    private fun unreadable(action: () -> Unit) {
        try { action(); fail("An unverified home must not become a count") }
        catch (_: MessageStoreUnavailable) { }
        catch (_: DraftUnavailable) { }
    }

    @Test fun aMissingGenerationIsUnreadableAndInspectionDoesNotEraseRecords() {
        seed()
        val messageBytes = file(messageDir).readBytes()
        val draftBytes = file(draftDir).readBytes()
        for (directory in listOf(messageDir, draftDir)) {
            assertTrue(directory.listFiles()!!.single { it.name.endsWith("generation") }.delete())
        }
        unreadable { messages.inspectHome(f.scope.origin) }
        unreadable { drafts.inspectHome(f.scope.origin) }
        assertArrayEquals(messageBytes, file(messageDir).readBytes())
        assertArrayEquals(draftBytes, file(draftDir).readBytes())
    }

    @Test fun anInvalidSignatureCannotBecomeAVerifiedMessageCount() {
        seed()
        val record = file(messageDir)
        record.writeText(record.readText().replace("Please check", "Changed text"))
        unreadable { messages.inspectHome(f.scope.origin) }
    }

    @Test fun filesMustMatchTheirAccountAndConversationNames() {
        seed()
        for (directory in listOf(messageDir, draftDir)) {
            val original = file(directory)
            val wrong = File(directory, original.name.substringBeforeLast('.') + "wrong.json")
            assertTrue(original.renameTo(wrong))
        }
        unreadable { messages.inspectHome(f.scope.origin) }
        unreadable { drafts.inspectHome(f.scope.origin) }
    }

    @Test fun changedSchedulingAtTheSameIdentityChangesTheInspectionRevision() {
        seed()
        val before = messages.inspectHome(f.scope.origin)
        val read = messages.read(f.scope)
        requireNotNull(messages.write(read, read.entries.map { it.copy(phase = MessagePhase.STOPPED) }))
        val after = messages.inspectHome(f.scope.origin)
        assertEquals(before.ids, after.ids)
        assertNotEquals(before.revision, after.revision)
    }

    @Test fun aBrokenFileOfAnotherHomeDoesNotChangeThisHomesResult() {
        seed()
        val beforeMessages = messages.inspectHome(f.scope.origin)
        val beforeDrafts = drafts.inspectHome(f.scope.origin)
        val oldMessages = messageDir.listFiles()!!.toSet()
        val oldDrafts = draftDir.listFiles()!!.toSet()
        val other = f.scope.copy(origin = "https://other.example.test")
        requireNotNull(messages.write(messages.read(other), listOf(f.entry())))
        val otherDraft = draft.copy(owner = other)
        requireNotNull(drafts.write(drafts.read(otherDraft), "other"))
        (messageDir.listFiles()!!.toSet() - oldMessages).single { it.extension == "json" }.writeText("broken")
        (draftDir.listFiles()!!.toSet() - oldDrafts).single { it.extension == "json" }.writeText("broken")
        assertEquals(beforeMessages.revision, messages.inspectHome(f.scope.origin).revision)
        assertEquals(beforeDrafts.revision, drafts.inspectHome(f.scope.origin).revision)
    }

    @Test fun emptyInspectionDoesNotInventAccountRecords() {
        assertTrue(messages.inspectHome(f.scope.origin).ids.isEmpty())
        assertTrue(drafts.inspectHome(f.scope.origin).ids.isEmpty())
        assertFalse(messageDir.listFiles()!!.any { it.extension == "json" })
        assertFalse(draftDir.listFiles()!!.any { it.extension == "json" })
    }
}
