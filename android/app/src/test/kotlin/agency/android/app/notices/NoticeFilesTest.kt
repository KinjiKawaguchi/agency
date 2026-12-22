package agency.android.app.notices

import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class NoticeFilesTest {
    @get:Rule val folder = TemporaryFolder()

    @Test fun theHomeFileHoldsTheOriginAndNothingElse() {
        val file = File(folder.root, "notices/home")
        NoticeHomeFile(file).write("https://node.example")
        assertEquals("https://node.example", file.readText())
        assertEquals("https://node.example", NoticeHomeFile(file).read()?.origin)
    }

    @Test fun clearingTheHomeRemovesTheFile() {
        val file = File(folder.root, "home")
        val home = NoticeHomeFile(file)
        home.write("https://node.example")
        home.clear()
        assertFalse(file.exists())
        assertNull(home.read())
    }

    @Test fun anAddressThatIsNotOneIsNoHome() {
        val file = File(folder.root, "home")
        file.writeText("not an address")
        assertNull(NoticeHomeFile(file).read())
        assertNull(NoticeHomeFile(File(folder.root, "none")).read())
    }

    @Test fun whatWasToldComesBackAndIsRemovedWithTheSignIn() {
        val file = File(folder.root, "told.json")
        val told = ToldFiles(file)
        val record = Told("alice", setOf("acme/app/r-1"), setOf("d-1"), mapOf("acme/app/coder" to 2L), setOf("acme/86dde98cf540b29e"),
            setOf("acme/0123456789abcdef/2026-12-20T00:00:00Z"))
        told.write(record)
        assertEquals(record, told.read())
        told.clear()
        assertFalse(file.exists())
        assertNull(told.read())
    }

    @Test fun aRecordWithoutHeldChangesIsReadAndSaysItKnowsNone() {
        val file = File(folder.root, "told.json")
        file.writeText("{\"account\":\"alice\",\"requests\":[\"acme/app/r-1\"],\"devices\":[],\"replies\":{}}")
        assertEquals(Told("alice", setOf("acme/app/r-1"), emptySet(), emptyMap(), heldChanges = null), ToldFiles(file).read())
    }

    @Test fun aRecordThatCannotBeReadIsNoRecord() {
        val file = File(folder.root, "told.json")
        file.writeText("{ not json")
        assertNull(ToldFiles(file).read())
        file.writeText("{\"account\":\"alice\",\"requests\":[],\"devices\":[],\"replies\":{},\"extra\":1}")
        assertNull(ToldFiles(file).read())
    }

    @Test fun aRecordOfAnAppThatDidNotTellOfTeamNodesIsStillRead() {
        val file = File(folder.root, "told.json")
        file.writeText("{\"account\":\"alice\",\"requests\":[\"acme/app/r-1\"],\"devices\":[],\"replies\":{}}")
        assertEquals(Told("alice", setOf("acme/app/r-1"), emptySet(), emptyMap(), teamNodes = emptySet()), ToldFiles(file).read())
    }

    @Test fun aWriteLeavesNoTemporaryFile() {
        val file = File(folder.root, "told.json")
        ToldFiles(file).write(Told("alice", emptySet(), emptySet(), emptyMap()))
        assertEquals(listOf("told.json"), folder.root.list()!!.toList())
    }
}
