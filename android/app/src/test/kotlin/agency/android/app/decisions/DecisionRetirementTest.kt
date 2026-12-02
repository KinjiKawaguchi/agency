package agency.android.app.decisions

import agency.android.app.enrollment.KeyScope
import java.io.File
import java.nio.channels.FileChannel
import java.nio.file.StandardOpenOption
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class DecisionRetirementTest {
    @get:Rule val temporary = TemporaryFolder()
    private val fixture = OutboxFixture()
    private val second = fixture.scope.copy(account = "bob")
    private val flat = fixture.scope.copy(account = "carol")
    private val other = fixture.scope.copy(origin = "http://127.0.0.1:4701")

    @Test fun restartAfterMarkerEachDeleteOrRenameNeverRestoresDiscardedDecisions() {
        // Marker sync, each of three removals, then the final rename sync.
        for (boundary in 1..5) {
            val directory = seed("read-$boundary")
            current(directory, second).writeText("{")
            interrupt(directory, boundary)
            val reopened = store(directory)
            for (scope in listOf(fixture.scope, second, flat)) {
                assertTrue("boundary $boundary, account ${scope.account}", reopened.read(scope).isEmpty())
                assertFalse(current(directory, scope).exists())
                assertFalse(legacy(directory, scope).exists())
            }
            assertFalse(pending(directory).exists())
            assertTrue(retired(directory).exists())
            assertEquals(1, reopened.read(other).size)
        }
    }

    @Test fun writeFinishesPendingRemovalBeforeKeepingANewDecision() {
        val directory = seed("write")
        interrupt(directory, 1)
        val fresh = fixture.kept.copy(commandId = "fresh-after-discard")
        store(directory).write(fixture.scope, listOf(fresh))
        assertFalse(pending(directory).exists())
        assertFalse(current(directory, second).exists())
        assertFalse(legacy(directory, flat).exists())
        assertEquals(listOf(fresh), store(directory).read(fixture.scope))
        assertEquals(1, store(directory).read(other).size)
    }

    @Test fun removeHomeFinishesAnExistingRetirementBeforeStartingAnother() {
        val directory = seed("remove-home")
        interrupt(directory, 2)
        // Only finishing the persisted intent may delete a file damaged after confirmation.
        current(directory, second).writeText("{")
        val result = runCatching { store(directory).removeHome(fixture.scope.origin) }
        assertTrue(result.isSuccess)
        assertFalse(current(directory, second).exists())
        assertFalse(pending(directory).exists())
        assertTrue(retired(directory).exists())
        assertEquals(1, store(directory).read(other).size)
    }

    @Test fun unfinishedDeletionRefusesReadsAndWritesUntilItCanFinish() {
        val directory = seed("obstructed")
        interrupt(directory, 1)
        val file = current(directory, fixture.scope)
        assertTrue(file.delete())
        assertTrue(file.mkdir())
        val obstruction = File(file, "entry").apply { writeText("fixture") }
        assertThrows(OutboxUnavailable::class.java) { store(directory).read(second) }
        assertThrows(OutboxUnavailable::class.java) { store(directory).write(second, listOf(fixture.kept.copy(account = "bob"))) }
        assertTrue(pending(directory).exists())
        assertTrue(obstruction.delete())
        assertTrue(store(directory).read(second).isEmpty())
        assertFalse(pending(directory).exists())
    }

    @Test fun invalidFlatEntriesNamingThisHomeDoNotBlockRetirement() {
        val entry = keptJson.encodeToString(fixture.kept.copy(account = "carol"))
        val mixed = keptJson.encodeToString(fixture.kept.copy(account = "bob"))
        val invalid = listOf(
            "version" to """{"version":2,"entries":[$entry]}""",
            "duplicate" to """{"version":1,"entries":[$entry,$entry]}""",
            "scope" to """{"version":1,"entries":[$entry,$mixed]}""",
        )
        for ((name, contents) in invalid) {
            val directory = seed("flat-$name")
            val file = legacy(directory, flat)
            file.writeText(contents)
            val result = runCatching { store(directory).removeHome(fixture.scope.origin) }
            assertTrue(result.isSuccess)
            assertTrue(file.exists())
            assertTrue(retired(directory).exists())
            assertTrue(store(directory).read(flat).isEmpty())
            assertFalse(file.exists())
        }
    }

    private fun seed(name: String): File {
        val directory = File(temporary.root, name)
        for (scope in listOf(fixture.scope, second, flat, other)) {
            store(directory).write(scope, listOf(fixture.kept.copy(home = scope.origin, account = scope.account)))
        }
        assertTrue(current(directory, flat).renameTo(legacy(directory, flat)))
        syncDirectory(directory)
        return directory
    }

    private fun interrupt(directory: File, boundary: Int) {
        var syncs = 0
        val crashing = FileDecisionStore(directory, clock = fixture.clock, syncDirectory = {
            syncDirectory(it)
            syncs++
            if (syncs == boundary) throw IllegalStateException("fixture interrupted retirement")
        })
        assertThrows(OutboxUnavailable::class.java) { crashing.removeHome(fixture.scope.origin) }
        assertEquals(boundary, syncs)
    }

    private fun store(directory: File) = FileDecisionStore(directory, clock = fixture.clock, syncDirectory = ::syncDirectory)
    private fun syncDirectory(directory: File) {
        FileChannel.open(directory.toPath(), StandardOpenOption.READ).use { it.force(true) }
    }
    private fun current(directory: File, scope: KeyScope) = File(directory, outboxFileName(scope))
    private fun legacy(directory: File, scope: KeyScope) = File(directory, scope.alias + ".json")
    private fun pending(directory: File) = File(directory, outboxHomePrefix(fixture.scope.origin) + "retiring")
    private fun retired(directory: File) = File(directory, outboxHomePrefix(fixture.scope.origin) + "retired")
}
