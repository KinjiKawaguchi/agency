package agency.android.app.talk.storage

import agency.android.app.talk.drafts.*
import agency.android.app.talk.outbox.*
import kotlinx.coroutines.*
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/** Serializes home inspection, writers and retirement. No writer may outlive its admitted session. */
internal class HostTalkStorage(val messages: MessageStore, val drafts: MessageDraftStore,
    private val retirements: FileTalkRetirements) {
    private val gate = Mutex()

    suspend fun <T> access(current: () -> Boolean, action: suspend () -> T): T = gate.withLock {
        currentCoroutineContext().ensureActive()
        if (!current()) throw CancellationException()
        val result = action()
        currentCoroutineContext().ensureActive()
        if (!current()) throw CancellationException()
        result
    }

    suspend fun inspect(origin: String, io: CoroutineDispatcher, complete: suspend (TalkHomeSnapshot) -> Unit) = gate.withLock {
        val snapshot = withContext(io) {
            val kept = try { messages.inspectHome(origin) } catch (_: MessageStoreUnavailable) { null }
            val written = try { drafts.inspectHome(origin) } catch (_: DraftUnavailable) { null }
            TalkHomeSnapshot(kept, written)
        }
        currentCoroutineContext().ensureActive()
        complete(snapshot)
    }

    /** Persist intent before removing credentials; replay it before every new admission. */
    suspend fun retireHomes(origins: Set<String>, io: CoroutineDispatcher,
        retireOtherStores: suspend (String) -> Unit) = gate.withLock {
        try {
            val pending = withContext(io) {
                origins.forEach(retirements::begin)
                retirements.pending()
            }
            for (origin in pending) {
                retireOtherStores(origin)
                withContext(io) {
                    messages.removeHome(origin)
                    drafts.removeHome(origin)
                    retirements.complete(origin)
                }
            }
        } catch (cancelled: CancellationException) { throw cancelled }
        catch (_: Exception) { throw TalkRetirementIncomplete() }
    }
}

internal class TalkRetirementIncomplete : Exception("Discarding kept messages and drafts is not finished.")
