package agency.android.app.talk.outbox

import java.io.File
import java.io.IOException
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

@org.junit.Ignore("#1857")
class MessageStoreCriteriaTest {
    @get:Rule val temporary = TemporaryFolder()
    private val fixture = MessageStoreFixture()
    private val scope get() = fixture.scope
    private fun store(directory: File) = FileMessageStore(directory, syncDirectory = {})

    @Test fun exactSignedDocumentAndSchedulingSurviveRestart() {
        val directory = temporary.newFolder()
        val store = store(directory)
        val entries = MessagePhase.entries.mapIndexed { index, phase ->
            fixture.entry(index.toString(16).padStart(32, '0'), phase = phase)
                .copy(attempts = index, nextAtEpochMillis = 1796342405000L, status = 503)
        }
        val snapshot = store.write(store.read(scope), entries)!!
        assertEquals(entries, snapshot.entries)
        assertEquals(entries, store(directory).read(scope).entries)
        assertEquals(snapshot.revision, store(directory).read(scope).revision)
        assertFalse(snapshot.toString().contains("日本語"))
        assertFalse(entries.first().toString().contains("Please"))
    }

    @Test fun discardLeavesATombstoneThatRejectsLateCompletionAndEmptyTickets() {
        val store = store(temporary.newFolder())
        val empty = store.read(scope)
        val entry = fixture.entry()
        val kept = store.write(empty, listOf(entry))!!
        val discarded = store.write(kept, emptyList())!!
        assertNotEquals(kept.revision, discarded.revision)
        assertNull(store.write(kept, listOf(entry.copy(phase = MessagePhase.SIGN_IN))))
        assertNull(store.write(empty, listOf(entry)))
        assertTrue(store.read(scope).entries.isEmpty())
    }

    @Test fun simultaneousTicketsCannotOverwriteAnotherMessage() {
        val store = store(temporary.newFolder())
        val first = store.read(scope)
        val second = store.read(scope)
        val entry = fixture.entry()
        assertNotNull(store.write(first, listOf(entry)))
        assertNull(store.write(second, emptyList()))
        assertEquals(listOf(entry), store.read(scope).entries)
    }

    @Test fun disconnectInvalidatesAllAccountsAndTicketsButPreservesOtherHomes() {
        val directory = temporary.newFolder()
        val store = store(directory)
        val bob = scope.copy(account = "bob")
        val other = scope.copy(origin = "http://127.0.0.1:4701")
        val entry = fixture.entry()
        val old = store.write(store.read(scope), listOf(entry))!!
        store.write(store.read(bob), listOf(fixture.entry(account = "bob")))
        store.write(store.read(other), listOf(entry))
        store.removeHome(scope.origin)
        assertTrue(store(directory).read(scope).entries.isEmpty())
        assertTrue(store(directory).read(bob).entries.isEmpty())
        assertEquals(listOf(entry), store(directory).read(other).entries)
        assertNull(store.write(old, listOf(entry)))
    }

    @Test fun crashAfterRetirementMarkerCannotRestoreOldMessages() {
        val directory = temporary.newFolder()
        val store = store(directory)
        val entry = fixture.entry()
        val old = store.write(store.read(scope), listOf(entry))!!
        val failing = FileMessageStore(directory, syncDirectory = { throw IOException("fixture") })
        assertThrows(MessageStoreUnavailable::class.java) { failing.removeHome(scope.origin) }
        assertTrue(store(directory).read(scope).entries.isEmpty())
        assertNull(store(directory).write(old, listOf(entry)))
        assertFalse(directory.walk().filter { it.isFile }.any { it.readText().contains("Please") })
    }

    @Test fun corruptHomeCanBeDiscardedWithoutReadingItsRecords() {
        val directory = temporary.newFolder()
        val store = store(directory)
        store.write(store.read(scope), listOf(fixture.entry()))
        directory.listFiles()!!.single { it.extension == "json" }.writeText("unreadable private contents")
        val failure = assertThrows(MessageStoreUnavailable::class.java) { store.read(scope) }
        assertNull(failure.cause)
        assertFalse(failure.toString().contains("private"))
        store.removeHome(scope.origin)
        assertTrue(store.read(scope).entries.isEmpty())
    }

    @Test fun failedFileSyncDoesNotPublishOrReplaceTheLastGoodQueue() {
        val directory = temporary.newFolder()
        val store = store(directory)
        val original = store.read(scope)
        val failing = FileMessageStore(directory, syncFile = { throw IOException("private fixture") }, syncDirectory = {})
        assertThrows(MessageStoreUnavailable::class.java) { failing.write(original, listOf(fixture.entry())) }
        assertEquals(original.revision, store(directory).read(scope).revision)
        assertTrue(store.read(scope).entries.isEmpty())
        assertFalse(directory.listFiles()!!.any { it.extension == "tmp" })
    }

    @Test fun tamperedSignatureWrongAccountAndWrongPublicKeyAreNeverRetained() {
        val store = store(temporary.newFolder())
        val ticket = store.read(scope)
        val entry = fixture.entry()
        val bad = listOf(entry.copy(document = entry.document.replace("Please", "Tampered")),
            entry.copy(publicKey = MessageStoreFixture().publicKey), fixture.entry(account = "bob"),
            entry.copy(document = "private"), entry.copy(publicKey = "private"))
        for (input in bad) {
            val error = assertThrows(MessageStoreUnavailable::class.java) { store.write(ticket, listOf(input)) }
            assertNull(error.cause)
            assertFalse(error.toString().contains("private"))
            assertTrue(store.read(scope).entries.isEmpty())
        }
    }

    @Test fun diskTamperingIsAReadFailureNeverAnEmptyOrSendableQueue() {
        val directory = temporary.newFolder()
        val store = store(directory)
        store.write(store.read(scope), listOf(fixture.entry()))
        val file = directory.listFiles()!!.single { it.extension == "json" }
        file.writeText(file.readText().replace("Please", "Tampered"))
        assertThrows(MessageStoreUnavailable::class.java) { store(directory).read(scope) }
    }

    @Test fun duplicateIdsOversizedMetadataAndInvalidSchedulingAreRefused() {
        val store = store(temporary.newFolder())
        val ticket = store.read(scope)
        val entry = fixture.entry()
        val bad = listOf(listOf(entry, entry), listOf(entry.copy(agentLabel = "x".repeat(4097))),
            listOf(entry.copy(attempts = -1)), listOf(entry.copy(nextAtEpochMillis = -1)),
            listOf(entry.copy(status = 600)), listOf(entry.copy(document = "x".repeat(65537))))
        for (entries in bad) assertThrows(MessageStoreUnavailable::class.java) { store.write(ticket, entries) }
        assertTrue(store.read(scope).entries.isEmpty())
    }
}
