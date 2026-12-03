package agency.android.app.talk.drafts

import agency.android.app.enrollment.KeyScope
import agency.android.client.talk.ConversationKey
import java.io.File
import java.io.FileOutputStream
import java.nio.channels.FileChannel
import java.nio.file.StandardOpenOption
import java.util.concurrent.Callable
import java.util.concurrent.Executors
import java.util.Random
import org.junit.Assert.*
import org.junit.Ignore
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

@Ignore("#1857: durable message drafts")
class MessageDraftStoreTest {
    @get:Rule val temporary = TemporaryFolder()
    private val scope = DraftScope(KeyScope("https://example.test", "alice"), ConversationKey("acme", "app", "builder"))
    private val directory get() = File(temporary.root, "drafts")
    private fun store(sync: (FileOutputStream) -> Unit = { it.fd.sync() }) =
        FileMessageDraftStore(directory, sync) { dir ->
            FileChannel.open(dir.toPath(), StandardOpenOption.READ).use { it.force(true) }
        }
    private fun save(text: String, target: DraftScope = scope): DraftSnapshot {
        val store = store()
        return requireNotNull(store.write(store.read(target), text))
    }

    @Test fun exactDraftSurvivesReopeningEvenWhenItCannotBeSent() {
        val text = " \n\t\r\u0000😀\uD800\uDC00\uD800 end \n" + "x".repeat(4001)
        save(text)
        assertEquals(text, store().read(scope).text)
        assertEquals("DraftSnapshot", store().read(scope).toString())
    }

    @Test fun generatedUtf16DraftsRoundTripWithoutTrimmingOrReplacement() {
        val random = Random(1857)
        val store = store()
        var ticket = store.read(scope)
        repeat(100) {
            val text = CharArray(random.nextInt(150)) { random.nextInt(65536).toChar() }.concatToString()
            ticket = requireNotNull(store.write(ticket, text))
            assertEquals(text, store().read(scope).text)
        }
    }

    @Test fun everyTargetComponentSeparatesDrafts() {
        val others = listOf(scope.copy(owner = scope.owner.copy(origin = "https://other.example.test")),
            scope.copy(owner = scope.owner.copy(account = "bob")),
            scope.copy(conversation = scope.conversation.copy(org = "other")),
            scope.copy(conversation = scope.conversation.copy(team = "other")),
            scope.copy(conversation = scope.conversation.copy(talkWith = "other")))
        save("first")
        others.forEachIndexed { index, other ->
            assertEquals("", store().read(other).text)
            save("other $index", other)
        }
        assertEquals("first", store().read(scope).text)
        others.forEachIndexed { index, other -> assertEquals("other $index", store().read(other).text) }
    }

    @Test fun lateWriteOrSignedCompletionCannotClearANewerDraftEvenIfTextReturns() {
        val store = store()
        val first = save("first")
        val second = requireNotNull(store.write(first, "second"))
        assertNull(store.write(first, ""))
        requireNotNull(store.write(second, "first"))
        assertNull(store.write(first, "late"))
        assertEquals("first", store.read(scope).text)
    }

    @Test fun clearingKeepsARevisionSoAnInitiallyEmptyTicketCannotReturn() {
        val store = store()
        val empty = store.read(scope)
        val kept = requireNotNull(store.write(empty, "first"))
        requireNotNull(store.write(kept, ""))
        assertNull(store.write(empty, "late"))
        assertEquals("", store().read(scope).text)
    }

    @Test fun anotherConversationDoesNotInvalidateTheMatchingCompletion() {
        val ticket = save("first")
        save("other", scope.copy(conversation = scope.conversation.copy(talkWith = "other")))
        assertNotNull(store().write(ticket, ""))
        assertEquals("", store().read(scope).text)
    }

    @Test fun concurrentStoresAcceptOnlyOneWriterForTheSameTicket() {
        val ticket = store().read(scope)
        val executor = Executors.newFixedThreadPool(2)
        try {
            val results = executor.invokeAll(listOf("one", "two").map { text -> Callable { store().write(ticket, text) } })
                .map { it.get() }
            assertEquals(1, results.count { it != null })
            assertEquals(results.filterNotNull().single().text, store().read(scope).text)
        } finally { executor.shutdownNow() }
    }

    @Test fun disconnectDropsEveryAccountAndRefusesLateWritesButKeepsOtherHomes() {
        val ticket = save("alice")
        val bob = scope.copy(owner = scope.owner.copy(account = "bob"))
        save("bob", bob)
        val other = scope.copy(owner = scope.owner.copy(origin = "https://other.example.test"))
        save("other", other)
        store().removeHome(scope.owner.origin)
        assertNull(store().write(ticket, "late"))
        assertEquals("", store().read(scope).text)
        assertEquals("", store().read(bob).text)
        assertEquals("other", store().read(other).text)
        save("new sign-in")
        assertEquals("new sign-in", store().read(scope).text)
    }

    @Test fun disconnectInvalidatesAnEmptyTicketAcrossReopening() {
        val ticket = store().read(scope)
        store().removeHome(scope.owner.origin)
        assertNull(store().write(ticket, "late"))
        assertEquals("", store().read(scope).text)
    }

    @Test fun aCorruptHomeCanBeDiscardedWithoutReadingItsContents() {
        val ticket = save("secret draft")
        directory.listFiles()!!.single().writeText("not JSON")
        assertThrows(DraftUnavailable::class.java) { store().read(scope) }
        store().removeHome(scope.owner.origin)
        assertEquals("", store().read(scope).text)
        assertNull(store().write(ticket, "late"))
    }

    @Test fun failedFileSyncLeavesTheCommittedDraftAndNoTemporaryText() {
        val ticket = save("committed")
        val broken = store { throw IllegalStateException("private details") }
        val failure = assertThrows(DraftUnavailable::class.java) { broken.write(ticket, "uncommitted") }
        assertNull(failure.cause)
        assertEquals("The message draft is unavailable", failure.message)
        assertEquals("committed", store().read(scope).text)
        assertEquals(1, directory.listFiles()!!.size)
    }

    @Test fun oversizedDraftIsRefusedWithoutReplacingTheExistingDraft() {
        val ticket = save("committed")
        assertThrows(DraftUnavailable::class.java) { store().write(ticket, "x".repeat(1024 * 1024)) }
        assertEquals("committed", store().read(scope).text)
    }

    @Test fun malformedAndUnsupportedFilesAreNotEmptyDrafts() {
        save("committed")
        val file = directory.listFiles()!!.single()
        for (text in listOf("{}", "{\"version\":99}", "null", "[1]")) {
            file.writeText(text)
            assertThrows(DraftUnavailable::class.java) { store().read(scope) }
        }
    }
}
