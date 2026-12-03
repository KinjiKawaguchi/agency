package agency.android.app.talk.drafts

import agency.android.app.enrollment.KeyScope
import agency.android.client.talk.ConversationKey
import java.io.File
import java.nio.file.Files
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class MessageDraftFilesTest {
    @get:Rule val temporary = TemporaryFolder()
    private val directory get() = File(temporary.root, "drafts")
    private val scope = DraftScope(KeyScope("https://example.test", "alice"), ConversationKey("acme", "app", "builder"))
    private fun store() = FileMessageDraftStore(directory, syncDirectory = {})
    private fun savedFile(): File {
        val store = store()
        requireNotNull(store.write(store.read(scope), "draft"))
        return directory.listFiles()!!.single { it.extension == "json" }
    }

    @Test fun versionHomeAndRecordIdentityAreCheckedBeforeReturningText() {
        val file = savedFile()
        val original = Json.parseToJsonElement(file.readText()).jsonObject
        val record = original.getValue("records").jsonArray.single().jsonObject
        val badRecords = listOf(record + ("account" to JsonPrimitive("../alice")),
            record + ("revision" to JsonPrimitive("not-a-uuid")), record + ("encodedText" to JsonPrimitive("AA==")))
        val variants = listOf(original + ("version" to JsonPrimitive(2)),
            original + ("home" to JsonPrimitive("https://other.example.test")),
            original + ("generation" to JsonPrimitive("not-a-uuid")),
            original + ("records" to JsonArray(listOf(record, record)))) + badRecords.map {
            original + ("records" to JsonArray(listOf(JsonObject(it))))
        }
        for (variant in variants) {
            file.writeText(JsonObject(variant).toString())
            assertThrows(DraftUnavailable::class.java) { store().read(scope) }
        }
    }

    @Test fun interruptedTemporaryWritesAreRemovedOnlyForTheirHome() {
        val first = savedFile()
        val other = scope.copy(owner = scope.owner.copy(origin = "https://other.example.test"))
        store().write(store().read(other), "other")
        val second = directory.listFiles()!!.single { it != first && it.extension == "json" }
        val abandoned = File(directory, first.name + ".interrupted.tmp").apply { writeText("unfinished private text") }
        val unrelated = File(directory, second.name + ".interrupted.tmp").apply { writeText("other text") }
        assertEquals("draft", store().read(scope).text)
        assertFalse(abandoned.exists())
        assertTrue(unrelated.exists())
        abandoned.writeText("another unfinished write")
        store().removeHome(scope.owner.origin)
        assertFalse(abandoned.exists())
        assertTrue(unrelated.exists())
    }

    @Test fun nonRegularOrOversizedFilesAreNeverReadAsEmptyDrafts() {
        val file = savedFile()
        file.writeBytes(ByteArray(1024 * 1024 + 1))
        assertThrows(DraftUnavailable::class.java) { store().read(scope) }
        assertTrue(file.delete())
        val other = File(temporary.root, "other.json").apply { writeText("private") }
        Files.createSymbolicLink(file.toPath(), other.toPath())
        assertThrows(DraftUnavailable::class.java) { store().read(scope) }
        store().removeHome(scope.owner.origin)
        assertEquals("private", other.readText())
        assertEquals("", store().read(scope).text)
    }

    @Test fun encodedEnvelopeIsBoundedAsWellAsTheInputText() {
        savedFile()
        val ticket = store().read(scope)
        assertThrows(DraftUnavailable::class.java) { store().write(ticket, "x".repeat(400_000)) }
        assertEquals("draft", store().read(scope).text)
    }

    @Test fun missingRecordsAreNotAnEmptyDraftFile() = missingField("records")

    @Test fun missingVersionIsNotAnImplicitCurrentVersion() = missingField("version")

    private fun missingField(field: String) {
        val file = savedFile()
        val original = Json.parseToJsonElement(file.readText()).jsonObject
        file.writeText(JsonObject(original - field).toString())
        assertThrows(DraftUnavailable::class.java) { store().read(scope) }
    }

    @Test fun oldRecoveryCannotReplaceAnUnreadableDraftFromANewSignIn() {
        savedFile().writeText("old unreadable")
        val old = assertThrows(DraftUnreadable::class.java) { store().read(scope) }.replacement
        store().removeHome(scope.owner.origin)
        val current = savedFile().apply { writeText("new unreadable") }
        assertNull(store().replaceUnreadable(old, "late"))
        assertEquals("new unreadable", current.readText())
    }

    @Test fun recoveryKeepsOtherAccountsAndConversationsExactlyAsWritten() {
        val file = savedFile()
        val original = file.readText()
        val others = listOf(scope.copy(owner = scope.owner.copy(account = "bob")),
            scope.copy(conversation = scope.conversation.copy(talkWith = "other")))
        others.forEach { store().write(store().read(it), "their text") }
        file.writeText("corrupt")
        val ticket = assertThrows(DraftUnreadable::class.java) { store().read(scope) }.replacement
        others.forEach { assertEquals("their text", store().read(it).text) }
        assertNotNull(store().replaceUnreadable(ticket, "new text"))
        others.forEach { assertEquals("their text", store().read(it).text) }
        assertEquals("new text", store().read(scope).text)
        assertNotEquals(original, file.readText())
    }

    @Test fun validButMismatchedGenerationOrConversationCannotBeRead() {
        val file = savedFile()
        val original = Json.parseToJsonElement(file.readText()).jsonObject
        val record = original.getValue("records").jsonArray.single().jsonObject
        val variants = listOf(original + ("generation" to JsonPrimitive(java.util.UUID.randomUUID().toString()))) +
            listOf("account" to "bob", "org" to "other", "team" to "other", "agent" to "other").map { (key, value) ->
                original + ("records" to JsonArray(listOf(JsonObject(record + (key to JsonPrimitive(value))))))
            }
        for (variant in variants) {
            file.writeText(JsonObject(variant).toString())
            assertThrows(DraftUnreadable::class.java) { store().read(scope) }
        }
    }

    @Test fun invalidConversationIdentifiersCannotCreateAStorageScope() {
        for (key in listOf(scope.conversation.copy(org = "../acme"), scope.conversation.copy(team = "UPPER"),
            scope.conversation.copy(talkWith = "../../agent"))) {
            assertThrows(IllegalArgumentException::class.java) { DraftScope(scope.owner, key) }
        }
    }
}
