package agency.android.app.talk.drafts

import agency.android.app.enrollment.KeyScope
import agency.android.client.talk.ConversationKey
import agency.android.talk.composer.*
import java.io.File
import kotlinx.coroutines.test.*
import kotlinx.coroutines.ExperimentalCoroutinesApi
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

@OptIn(ExperimentalCoroutinesApi::class)
class StoredDraftSessionTest {
    @get:Rule val temporary = TemporaryFolder()
    private val scope = DraftScope(KeyScope("https://example.test", "alice"), ConversationKey("acme", "app", "builder"))
    private val initial = MessageComposition(MessageScope(scope.owner.origin, scope.owner.account, scope.conversation),
        "Builder", MessageReadiness.READY)
    private fun store() = FileMessageDraftStore(File(temporary.root, "drafts"), syncDirectory = {})

    @Test fun realFilesRestoreReplaceAndClearThroughTheSuspendingAdapter() = runTest {
        val store = store(); store.write(store.read(scope), "old")
        val editor = MessageDraftSession(initial, backgroundScope, StoredDrafts(store, StandardTestDispatcher(testScheduler)))
        runCurrent(); assertEquals("old", editor.state.value.composition.draft)
        editor.edit("new"); runCurrent(); assertEquals("new", store().read(scope).text)
        val attempt = editor.begin()!!; editor.complete(attempt, MessageCompletion.KEPT)
        runCurrent(); assertEquals("", store().read(scope).text)
        editor.close()
    }

    @Test fun anAbsentDraftHasNoNoticeAndReadinessRemainsTheHostsDecision() = runTest {
        val editor = MessageDraftSession(initial, backgroundScope, StoredDrafts(store(), StandardTestDispatcher(testScheduler)))
        runCurrent()
        assertEquals("", editor.state.value.composition.draft)
        assertFalse(editor.state.value.unreadable); assertFalse(editor.state.value.saveFailed)
        editor.edit("ready"); runCurrent(); assertTrue(editor.state.value.composition.canSubmit)
        editor.readiness(MessageReadiness.SIGN_IN); assertFalse(editor.state.value.composition.canSubmit)
        editor.readiness(MessageReadiness.READY); assertTrue(editor.state.value.composition.canSubmit)
        editor.close()
    }

    @Test fun unreadableFilesNeedAnEditAndRetirementPreventsLaterWrites() = runTest {
        val store = store(); store.write(store.read(scope), "old")
        val file = File(temporary.root, "drafts").listFiles()!!.single { it.extension == "json" }
        file.writeText("unreadable")
        val editor = MessageDraftSession(initial, backgroundScope, StoredDrafts(store, StandardTestDispatcher(testScheduler)))
        runCurrent(); assertTrue(editor.state.value.unreadable); assertEquals("unreadable", file.readText())
        editor.edit("replacement"); runCurrent(); assertEquals("replacement", store().read(scope).text)
        assertFalse(editor.state.value.unreadable)
        store.removeHome(scope.owner.origin)
        editor.edit("late"); runCurrent(); editor.edit("later"); runCurrent()
        assertTrue(editor.state.value.saveFailed); assertEquals("", store().read(scope).text)
        assertTrue(editor.state.value.composition.canSubmit)
        editor.close()
    }
}
