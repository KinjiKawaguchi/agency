package agency.android.app.talk.storage

import agency.android.app.talk.drafts.*
import agency.android.app.talk.outbox.*
import kotlinx.coroutines.*
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/** Serializes home inspection and retirement. No writer may outlive its admitted session. */
internal class HostTalkStorage(val messages: MessageStore, val drafts: MessageDraftStore) {
    private val gate = Mutex()

    suspend fun inspect(origin: String, io: CoroutineDispatcher, complete: suspend (TalkHomeSnapshot) -> Unit) = gate.withLock {
        val snapshot = withContext(io) {
            val kept = try { messages.inspectHome(origin) } catch (_: MessageStoreUnavailable) { null }
            val written = try { drafts.inspectHome(origin) } catch (_: DraftUnavailable) { null }
            TalkHomeSnapshot(kept, written)
        }
        currentCoroutineContext().ensureActive()
        complete(snapshot)
    }

    suspend fun removeHome(origin: String, io: CoroutineDispatcher) = gate.withLock {
        try {
            withContext(io) { messages.removeHome(origin); drafts.removeHome(origin) }
        } catch (cancelled: CancellationException) { throw cancelled }
        catch (_: Exception) { throw TalkRetirementIncomplete() }
    }
}

internal class TalkRetirementIncomplete : Exception("Discarding kept messages and drafts is not finished.")
