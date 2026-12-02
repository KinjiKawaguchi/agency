package agency.android.app.decisions

import agency.android.app.enrollment.KeyScope
import agency.android.inbox.decision.*
import java.io.File
import java.nio.channels.FileChannel
import java.nio.file.StandardOpenOption
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class DecisionStoreTest {
    @get:Rule val temporary = TemporaryFolder()
    private val fixture = OutboxFixture()

    @Test fun durableRoundTripRebindsOnlyTheUiSession() {
        val directory = File(temporary.root, "decisions")
        val store = store(directory)
        store.write(fixture.scope, listOf(fixture.kept))
        val restored = store(directory).read(fixture.scope).single().checked(fixture.scope, "new-session", fixture.at)
        assertEquals(fixture.document, restored.kept.document)
        assertEquals(fixture.at, restored.signedAt)
        assertEquals(fixture.command.copy(session = "new-session"), restored.recent.command)
        assertEquals(fixture.recent.item, restored.recent.item)
        assertEquals(fixture.recent.draft, restored.recent.draft)
        assertEquals("approved-android", restored.signer)
        assertTrue(store.read(fixture.scope.copy(account = "bob")).isEmpty())
        assertTrue(store.read(fixture.scope.copy(origin = "http://127.0.0.1:4701")).isEmpty())
        store.write(fixture.scope, emptyList())
        assertTrue(store(directory).read(fixture.scope).isEmpty())
        assertEquals(0, directory.listFiles()!!.size)
    }

    @Test fun invalidSignaturesAndChangedScopeOrResponseAreNeverRestored() {
        val other = OutboxFixture()
        val altered = listOf(fixture.kept.copy(document = fixture.document.replace("Approved", "Changed")),
            fixture.kept.copy(document = fixture.document + " "), fixture.kept.copy(publicKey = other.publicKey),
            fixture.kept.copy(account = "bob"), fixture.kept.copy(home = "http://127.0.0.1:4701"),
            fixture.kept.copy(commandId = other.command.id), fixture.kept.copy(text = "Changed"),
            fixture.kept.copy(text = "Changed", draftText = "Changed"),
            fixture.kept.copy(choice = "no", draftChoice = "no"),
            fixture.kept.copy(choice = "no"), fixture.kept.copy(draftChoice = "no"),
            fixture.kept.copy(view = fixture.kept.view.copy(team = "other")),
            fixture.kept.copy(view = fixture.kept.view.copy(request = fixture.item.request.copy(
                answerWith = fixture.item.request.answerWith.copy(target = "other")))))
        for (record in altered) assertThrows(OutboxUnavailable::class.java) {
            record.checked(fixture.scope, fixture.session, fixture.at)
        }
    }

    @Test fun signInAndFinalOutcomesSurviveAndExpiryUsesTheOriginalWholeSecond() {
        val directory = File(temporary.root, "decisions")
        val store = store(directory)
        val outcomes = listOf(DecisionResult.Retryable(fixture.at, kind = RetryKind.SIGN_IN),
            DecisionResult.Refused(DecisionReason.fromNode("already decided", 409)),
            DecisionResult.Unexpected(418))
        for (result in outcomes) {
            store.write(fixture.scope, listOf(fixture.kept.completed(result)))
            val actual = store(directory).read(fixture.scope).single().checked(fixture.scope, "restored", fixture.at).recent.result
            assertEquals(result.javaClass, actual!!.javaClass)
            if (actual is DecisionResult.Retryable) assertEquals(RetryKind.SIGN_IN, actual.kind)
            if (actual is DecisionResult.Refused) {
                assertEquals(409, actual.reason.status); assertEquals("already decided", actual.reason.text)
            }
        }
        val last = fixture.at.plusSeconds(604800).plusMillis(999)
        assertTrue(fixture.kept.checked(fixture.scope, fixture.session, last).recent.result is DecisionResult.Retryable)
        assertEquals(DecisionResult.Expired, fixture.kept.checked(fixture.scope, fixture.session, last.plusMillis(1)).recent.result)
        assertThrows(OutboxUnavailable::class.java) { fixture.kept.checked(fixture.scope, fixture.session, fixture.at.minusSeconds(301)) }
    }

    @Test fun corruptFilesAndUnsupportedVersionsNeverLookLikeAnEmptyQueue() {
        val directory = File(temporary.root, "decisions")
        val store = store(directory)
        store.write(fixture.scope, listOf(fixture.kept))
        val file = directory.listFiles()!!.single()
        val original = file.readText()
        for (contents in listOf("{", original.replace("\"version\":1", "\"version\":2"))) {
            file.writeText(contents)
            assertThrows(OutboxUnavailable::class.java) { store.read(fixture.scope) }
        }
        file.writeBytes(byteArrayOf(0xff.toByte()))
        assertThrows(OutboxUnavailable::class.java) { store.read(fixture.scope) }
        file.writeText(original + " ".repeat(4 * 1024 * 1024))
        assertThrows(OutboxUnavailable::class.java) { store.read(fixture.scope) }
    }

    @Test fun scopeDuplicatesLimitsAndSyncFailuresRefuseTheWrite() {
        val directory = File(temporary.root, "decisions")
        val store = store(directory)
        for (entries in listOf(listOf(fixture.kept.copy(account = "bob")), List(2) { fixture.kept },
            List(51) { fixture.kept.copy(commandId = "entry-$it") },
            listOf(fixture.kept.copy(draftText = "x".repeat(MAX_KEPT_DECISION_BYTES))))) {
            assertThrows(OutboxUnavailable::class.java) { store.write(fixture.scope, entries) }
        }
        assertTrue(store.read(fixture.scope).isEmpty())
        store.write(fixture.scope, listOf(fixture.kept))
        val failingSync = FileDecisionStore(directory, syncFile = { throw IllegalStateException("cannot sync") }, clock = fixture.clock) { }
        assertThrows(OutboxUnavailable::class.java) { failingSync.write(fixture.scope, listOf(fixture.kept)) }
        assertEquals(fixture.document, store.read(fixture.scope).single().document)
        val broken = FileDecisionStore(directory, clock = fixture.clock) { throw IllegalStateException("private filesystem detail") }
        val failure = assertThrows(OutboxUnavailable::class.java) { broken.write(fixture.scope, emptyList()) }
        assertFalse(failure.toString().contains("private"))
        assertNull(failure.cause)
    }

    @Test fun recoveryRemovesEveryAccountAtOneHomeButKeepsOtherHomes() {
        val directory = File(temporary.root, "decisions")
        val store = store(directory)
        val anotherAccount = fixture.scope.copy(account = "bob")
        val anotherHome = fixture.scope.copy(origin = "http://127.0.0.1:4701")
        store.write(fixture.scope, listOf(fixture.kept))
        store.write(anotherAccount, listOf(fixture.kept.copy(account = "bob")))
        store.write(anotherHome, listOf(fixture.kept.copy(home = anotherHome.origin)))
        store.removeHome(fixture.scope.origin)
        assertTrue(store.read(fixture.scope).isEmpty())
        assertTrue(store.read(anotherAccount).isEmpty())
        assertEquals(1, store.read(anotherHome).size)
        assertEquals(1, directory.listFiles()!!.count { it.extension == "json" })
    }

    @Test fun confirmedRecoveryDiscardsInvalidContentsWithinTheSelectedHomeNamespace() {
        val directory = File(temporary.root, "decisions")
        val store = store(directory)
        store.write(fixture.scope, listOf(fixture.kept))
        val original = File(directory, outboxFileName(fixture.scope))
        val saved = original.readText()
        val other = fixture.scope.copy(origin = "http://127.0.0.1:4701")
        val unrelated = File(directory, outboxFileName(other)).apply { writeText("{") }
        val invalid = listOf("{", saved.replace("\"version\":1", "\"version\":2"),
            "x".repeat(4 * 1024 * 1024 + 1), saved.replace(fixture.scope.origin, other.origin))
        for (contents in invalid) {
            original.writeText(contents)
            store.removeHome(fixture.scope.origin)
            assertFalse(original.exists())
            assertTrue(store(directory).read(fixture.scope).isEmpty())
            assertEquals("{", unrelated.readText())
        }
        val misplaced = File(directory, outboxHomePrefix(fixture.scope.origin) + "unknown.json")
        misplaced.writeText(saved)
        store.removeHome(fixture.scope.origin)
        assertFalse(misplaced.exists())
        store(directory).write(fixture.scope, listOf(fixture.kept))
        assertEquals(listOf(fixture.kept), store(directory).read(fixture.scope))
    }

    private fun store(directory: File): FileDecisionStore = FileDecisionStore(directory, clock = fixture.clock) {
        FileChannel.open(it.toPath(), StandardOpenOption.READ).use { channel -> channel.force(true) }
    }
}
