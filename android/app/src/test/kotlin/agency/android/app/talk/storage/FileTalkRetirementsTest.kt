package agency.android.app.talk.storage

import java.io.File
import java.io.IOException
import java.nio.file.Files
import org.junit.*
import org.junit.Assert.*
import org.junit.rules.TemporaryFolder

class FileTalkRetirementsTest {
    @get:Rule val temporary = TemporaryFolder()
    private val directory get() = File(temporary.root, "retirements")
    private val origin = "https://home.example.test"
    private fun store() = FileTalkRetirements(directory, syncDirectory = {})
    private fun marker() = directory.listFiles()!!.single { it.extension == "pending" }

    @Test fun absentJournalIsEmptyAndDoesNotCreateAnything() {
        assertTrue(store().pending().isEmpty())
        assertFalse(directory.exists())
    }

    @Test fun reopenedJournalKeepsOnlyCanonicalHomeNamesAndCompletesOneHome() {
        val other = "https://other.example.test"
        store().begin(origin); store().begin(other)
        assertEquals(setOf(origin, other), store().pending())
        assertEquals(setOf(origin, other), directory.listFiles()!!.map { it.readText() }.toSet())
        assertTrue(directory.listFiles()!!.all { it.name.matches(Regex("[0-9a-f]{64}\\.pending")) })
        store().complete(origin)
        assertEquals(setOf(other), store().pending())
    }

    @Test fun failedRenameSyncLeavesAnIntentThatRecoverySynchronizes() {
        val failing = FileTalkRetirements(directory, syncDirectory = {
            if (it == directory) throw IOException("sync unavailable")
        })
        assertThrows(TalkRetirementIncomplete::class.java) { failing.begin(origin) }
        var synced = emptyList<File>()
        val restarted = FileTalkRetirements(directory, syncDirectory = { synced = synced + it })
        assertEquals(setOf(origin), restarted.pending())
        assertEquals(listOf(temporary.root, directory), synced)
    }

    @Test fun writeSyncMustSucceedBeforeTheMarkerIsPublished() {
        val failing = FileTalkRetirements(directory, syncFile = { throw IOException("sync unavailable") }, syncDirectory = {})
        assertThrows(TalkRetirementIncomplete::class.java) { failing.begin(origin) }
        assertTrue(store().pending().isEmpty())
        assertTrue(directory.listFiles()!!.isEmpty())
    }

    @Test fun sameHomeBeginSynchronizesAnExistingMarkerBeforeReturning() {
        store().begin(origin)
        var synced = emptyList<File>()
        FileTalkRetirements(directory, syncDirectory = { synced = synced + it }).begin(origin)
        assertEquals(listOf(temporary.root, directory), synced)
    }

    @Test fun completeSynchronizesRemoval() {
        store().begin(origin)
        var synced = emptyList<File>()
        FileTalkRetirements(directory, syncDirectory = { synced = synced + it }).complete(origin)
        assertEquals(listOf(directory), synced)
        assertTrue(store().pending().isEmpty())
    }

    @Test fun mismatchedHomeCannotBeReplayedOrSilentlyReplaced() {
        store().begin(origin); marker().writeText("https://other.example.test")
        assertThrows(TalkRetirementIncomplete::class.java) { store().pending() }
        assertThrows(TalkRetirementIncomplete::class.java) { store().begin(origin) }
        assertEquals("https://other.example.test", marker().readText())
    }

    @Test fun oversizedInvalidUtf8AndSymlinkMarkersAreUnreadable() {
        store().begin(origin)
        val marker = marker()
        marker.writeBytes(ByteArray(2049) { 'a'.code.toByte() })
        assertThrows(TalkRetirementIncomplete::class.java) { store().pending() }
        marker.writeBytes(byteArrayOf(0xc3.toByte(), 0x28))
        assertThrows(TalkRetirementIncomplete::class.java) { store().pending() }
        marker.delete()
        val external = File(temporary.root, "elsewhere").apply { writeText(origin) }
        Files.createSymbolicLink(marker.toPath(), external.toPath())
        assertThrows(TalkRetirementIncomplete::class.java) { store().pending() }
        assertEquals(origin, external.readText())
    }

    @Test fun rejectedOriginsDoNotCreateARecordOrExposeTheirInputInErrors() {
        for (value in listOf("https://home.example.test/secret", "not an origin", "https://home.example.test/")) {
            val failure = assertThrows(TalkRetirementIncomplete::class.java) { store().begin(value) }
            assertEquals("Discarding kept messages and drafts is not finished.", failure.message)
        }
        assertTrue(store().pending().isEmpty())
    }
}
