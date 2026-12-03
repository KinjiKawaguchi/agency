package agency.android.app.talk.drafts

import agency.android.talk.composer.*
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.StateFlow

internal data class MessageDraftState(val composition: MessageComposition,
    val saveFailed: Boolean = false, val unreadable: Boolean = false)

/** One editor lifetime, owned by the admitted connection rather than a recomposition. */
internal class MessageDraftSession(initial: MessageComposition, jobs: CoroutineScope, persistence: DraftPersistence) {
    val state: StateFlow<MessageDraftState> = TODO("#1857")
    fun edit(text: String) { TODO("#1857") }
    fun readiness(value: MessageReadiness) { TODO("#1857") }
    fun begin(): MessageSubmission? = TODO("#1857")
    fun complete(attempt: MessageSubmission, result: MessageCompletion) { TODO("#1857") }
    fun close() { TODO("#1857") }
}
