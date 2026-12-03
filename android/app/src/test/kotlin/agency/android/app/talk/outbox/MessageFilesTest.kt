package agency.android.app.talk.outbox

import java.io.File
import java.io.IOException
import java.nio.file.Files
import kotlin.random.Random
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import kotlinx.serialization.json.*

class MessageFilesTest {
    @get:Rule val temporary = TemporaryFolder()
    private val fixture = MessageStoreFixture()
    private val scope get() = fixture.scope
    private fun store(directory: File) = FileMessageStore(directory, syncDirectory = {})

    @Test fun generatedUnicodeDocumentsRoundTripWithoutResigningOrChangingBytes() {
        val random = Random(1857)
        val store = store(temporary.newFolder())
        val alphabet = listOf("A", "日", "😀", "\t", "\n", "\"", "\\", "é")
        repeat(40) { index ->
            val text = "message " + List(random.nextInt(1, 300)) { alphabet.random(random) }.joinToString("")
            val entry = fixture.entry(index.toString(16).padStart(32, '0'), text = text)
            val written = store.write(store.read(scope), listOf(entry))!!
            assertEquals(listOf(entry), store.read(scope).entries)
            assertEquals(listOf(entry), written.entries)
        }
    }

    @Test fun retiredWriterDoesNotRecreateTheDisconnectedAccountsFile() {
        val directory = temporary.newFolder()
        val store = store(directory)
        val entry = fixture.entry()
        val ticket = store.write(store.read(scope), listOf(entry))!!
        store.removeHome(scope.origin)
        assertFalse(directory.listFiles()!!.any { it.extension == "json" })
        assertNull(store.write(ticket, listOf(entry)))
        assertFalse(directory.listFiles()!!.any { it.extension == "json" })
    }

    @Test fun missingFieldsWrongVersionAndScopeNeverBecomeDefaults() {
        val directory = temporary.newFolder()
        val store = store(directory)
        store.write(store.read(scope), listOf(fixture.entry()))
        val file = directory.listFiles()!!.single { it.extension == "json" }
        val original = Json.parseToJsonElement(file.readText()).jsonObject
        val wrong = original.keys.map { JsonObject(original - it) } + listOf(
            JsonObject(original + ("version" to JsonPrimitive(2))),
            JsonObject(original + ("home" to JsonPrimitive("http://127.0.0.1:4701"))),
            JsonObject(original + ("account" to JsonPrimitive("bob"))),
            JsonObject(original + ("generation" to JsonPrimitive("00000000-0000-0000-0000-000000000000"))),
            JsonObject(original + ("revision" to JsonPrimitive("not-a-revision"))))
        for (document in wrong) {
            file.writeText(document.toString())
            assertThrows(MessageStoreUnavailable::class.java) { store.read(scope) }
        }
    }

    @Test fun oversizedAndSymbolicRecordsAreRefusedAndCanBeDiscarded() {
        val directory = temporary.newFolder()
        val store = store(directory)
        store.read(scope)
        val file = directory.listFiles()!!.single { it.extension == "json" }
        val original = file.readText()
        file.writeBytes(ByteArray(4 * 1024 * 1024 + 1))
        assertThrows(MessageStoreUnavailable::class.java) { store.read(scope) }
        Files.delete(file.toPath())
        val outside = temporary.newFile().apply { writeText(original) }
        Files.createSymbolicLink(file.toPath(), outside.toPath())
        assertThrows(MessageStoreUnavailable::class.java) { store.read(scope) }
        store.removeHome(scope.origin)
        assertEquals(original, outside.readText())
        assertTrue(store.read(scope).entries.isEmpty())
    }

    @Test fun missingOrUnreadableMarkerDoesNotSilentlyEraseExistingMessages() {
        val directory = temporary.newFolder()
        val store = store(directory)
        store.write(store.read(scope), listOf(fixture.entry()))
        val marker = directory.listFiles()!!.single { it.extension == "generation" }
        val generation = marker.readText()
        for (bad in listOf<String?>(null, "private")) {
            if (bad == null) marker.delete() else marker.writeText(bad)
            assertThrows(MessageStoreUnavailable::class.java) { store.read(scope) }
            marker.writeText(generation)
        }
        assertEquals(1, store.read(scope).entries.size)
        marker.writeText("unreadable")
        store.removeHome(scope.origin)
        assertTrue(store.read(scope).entries.isEmpty())
    }

    @Test fun failedDirectorySyncNeverReturnsASuccessfulWriteTicket() {
        val directory = temporary.newFolder()
        val store = store(directory)
        val ticket = store.read(scope)
        var calls = 0
        val failing = FileMessageStore(directory, syncDirectory = {
            calls += 1
            if (calls == 2) throw IOException("fixture")
        })
        val entry = fixture.entry()
        assertThrows(MessageStoreUnavailable::class.java) { failing.write(ticket, listOf(entry)) }
        // A rename followed by failed directory sync has an indeterminate outcome; reopen checks it.
        assertEquals(listOf(entry), store.read(scope).entries)
        assertNull(store.write(ticket, emptyList()))
    }

    @Test fun fiftyMessagesFitButAnAdditionalOneDoesNotReplaceThem() {
        val store = store(temporary.newFolder())
        val entries = (0..50).map { fixture.entry(it.toString(16).padStart(32, '0')) }
        val kept = store.write(store.read(scope), entries.take(50))!!
        assertThrows(MessageStoreUnavailable::class.java) { store.write(kept, entries) }
        assertEquals(entries.take(50), store.read(scope).entries)
    }

    @Test fun otherHomesCorruptRecordDoesNotBlockReadWriteOrDisconnect() {
        val directory = temporary.newFolder()
        val store = store(directory)
        val other = scope.copy(origin = "http://127.0.0.1:4701")
        store.write(store.read(other), listOf(fixture.entry()))
        val file = directory.listFiles()!!.single { it.extension == "json" }
        file.writeText("unreadable")
        store.write(store.read(scope), listOf(fixture.entry()))
        store.removeHome(scope.origin)
        assertTrue(store.read(scope).entries.isEmpty())
        assertEquals("unreadable", file.readText())
    }
}
