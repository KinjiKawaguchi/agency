package agency.android.app.desk

import kotlinx.coroutines.*
import kotlinx.coroutines.test.*
import org.junit.Assert.*
import org.junit.Ignore
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
@Ignore("#1857: disconnect must include kept messages and drafts")
class DisconnectTalkCriteriaTest {
    @Test fun everyKeptOrUnreadableCategoryNeedsConsentEvenWithNoDecisions() = runTest {
        for (message in listOf(emptySet(), setOf("message"), null)) {
            for (draft in listOf(emptySet(), setOf("draft"), null)) {
                var leaves = 0
                val snapshot = DisconnectSnapshot(emptySet(), message, draft)
                val guard = DisconnectGuard(backgroundScope, { it(snapshot) }, { leaves++ })
                guard.request(); runCurrent()
                val empty = message == emptySet<String>() && draft == emptySet<String>()
                assertEquals(if (empty) 1 else 0, leaves)
                if (!empty) {
                    assertEquals(snapshot, (guard.state.value as DisconnectPrompt.Confirm).snapshot)
                    guard.confirm(); runCurrent(); assertEquals(1, leaves)
                }
            }
        }
    }

    @Test fun changedMessagesDraftsAndRevisionAskAgainAtTheSameCount() = runTest {
        var fresh = DisconnectSnapshot(setOf("decision"), setOf("message-a"), setOf("draft-a"), "revision-a")
        var leaves = 0
        val guard = DisconnectGuard(backgroundScope, { it(fresh) }, { leaves++ })
        guard.request(); runCurrent()
        val changes = listOf(fresh.copy(messageIds = setOf("message-b")), fresh.copy(draftIds = setOf("draft-b")),
            fresh.copy(revision = "revision-b"), fresh.copy(messageIds = null), fresh.copy(draftIds = null))
        for (changed in changes) {
            fresh = changed
            guard.confirm(); runCurrent()
            assertEquals(0, leaves)
            assertEquals(fresh, (guard.state.value as DisconnectPrompt.Confirm).snapshot)
        }
        guard.confirm(); runCurrent(); assertEquals(1, leaves)
    }

    @Test fun cancelKeepsEveryCategoryAndRejectsALateInspection() = runTest {
        val kept = DisconnectSnapshot(setOf("decision"), setOf("message"), setOf("draft"))
        var saved = kept
        var late: ((DisconnectSnapshot) -> Unit)? = null
        val guard = DisconnectGuard(backgroundScope, { late = it }, { saved = DisconnectSnapshot(emptySet()) })
        guard.request(); runCurrent(); guard.cancel()
        late!!(kept)
        assertNull(guard.state.value); assertEquals(kept, saved)
        late!!(DisconnectSnapshot(emptySet()))
        assertEquals(kept, saved)
    }

    @Test fun anOldInspectionCannotReplaceANewerPrompt() = runTest {
        var callbacks = emptyList<(DisconnectSnapshot) -> Unit>()
        var leaves = 0
        val guard = DisconnectGuard(backgroundScope, { callbacks = callbacks + it }, { leaves++ })
        guard.request(); runCurrent(); guard.cancel(); guard.request(); runCurrent()
        val fresh = DisconnectSnapshot(emptySet(), setOf("message"))
        callbacks.last()(fresh)
        callbacks.first()(DisconnectSnapshot(emptySet()))
        assertEquals(0, leaves)
        assertEquals(fresh, (guard.state.value as DisconnectPrompt.Confirm).snapshot)
    }
}
