package agency.android.app.talk.outbox

import agency.android.client.talk.MessageSendResult
import agency.android.client.node.Failure
import agency.android.client.node.NodeFailure
import java.io.IOException
import java.time.Clock
import kotlinx.coroutines.*
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/** Own one controller per admitted session; cancel and join its caller before retiring the home. */
internal class MessageDelivery(
    initial: MessageSnapshot, private val store: MessageStore, private val current: () -> Boolean,
    private val authorized: suspend (KeptMessage) -> Boolean,
    private val send: suspend (KeptMessage) -> MessageSendResult,
    private val clock: Clock, private val io: CoroutineDispatcher,
) {
    private val gate = Mutex()
    private var saved = initial
    private var broken = false
    private var needsSignIn = initial.entries.any { it.phase == MessagePhase.SIGN_IN }
    /** The messages the node accepted, kept in memory only until the caller sees their copy in the conversation: the store has already let go of them. */
    private var taken = emptyList<KeptMessage>()

    suspend fun keep(entry: KeptMessage) = locked {
        fresh()
        require(entry.phase == MessagePhase.QUEUED && entry.attempts == 0 &&
            entry.nextAtEpochMillis == null && entry.status == null)
        persist(saved.entries + if (needsSignIn) entry.copy(phase = MessagePhase.SIGN_IN) else entry)
    }

    suspend fun entries(): List<KeptMessage> = locked { fresh(); saved.entries.toList() }

    /** Accepted by the node and not yet settled, oldest first. They are as they were when first kept: a try that did not take is no part of how they stand. */
    suspend fun taken(): List<KeptMessage> = locked { taken.toList() }

    /** Lets go of the accepted messages that `isShownFromTheNode` says the conversation holds now. */
    suspend fun settleTaken(isShownFromTheNode: (KeptMessage) -> Boolean) = locked {
        taken = taken.filterNot(isShownFromTheNode)
    }

    /** One attempt per call; the host owns the cancellable timer and then reads the updated entries. */
    suspend fun advance(): Boolean = locked {
        fresh(); expire()
        if (needsSignIn) return@locked false
        val entry = saved.entries.firstOrNull { it.phase == MessagePhase.QUEUED &&
            (it.nextAtEpochMillis == null || it.nextAtEpochMillis <= clock.millis()) }
            ?: return@locked false
        deliver(entry, manual = false)
    }

    /** Only a locally stopped message may retry its original document; a refusal needs a new draft. */
    suspend fun retry(document: String): Boolean = locked {
        fresh(); expire()
        if (needsSignIn) return@locked false
        val entry = saved.entries.firstOrNull { it.document == document && it.phase == MessagePhase.STOPPED }
            ?: return@locked false
        deliver(entry, manual = true)
    }

    /** Call only after successful admission to this same home/account, never after merely opening a browser. */
    suspend fun signedIn() = locked {
        fresh(); expire()
        persist(saved.entries.map { if (it.phase == MessagePhase.SIGN_IN)
            it.copy(phase = MessagePhase.QUEUED, nextAtEpochMillis = null, status = null) else it })
        needsSignIn = false
    }

    suspend fun discard(document: String) = locked {
        fresh()
        persist(saved.entries.filterNot { it.document == document })
    }

    suspend fun wakeAt(): Long? = locked {
        fresh(); expire()
        saved.entries.mapNotNull { entry -> when (entry.phase) {
            MessagePhase.SIGN_IN -> entry.deadline()
            MessagePhase.QUEUED -> if (needsSignIn) entry.deadline()
                else minOf(entry.deadline(), entry.nextAtEpochMillis ?: clock.millis())
            else -> null
        } }.minOrNull()
    }

    private suspend fun deliver(entry: KeptMessage, manual: Boolean): Boolean {
        val result = try {
            if (!authorized(entry)) return false
            fresh()
            if (!manual && entry.deadline() <= clock.millis()) { expire(); return false }
            send(entry)
        } catch (cancelled: CancellationException) { throw cancelled }
        catch (_: IOException) { MessageSendResult.Retryable() }
        catch (failure: NodeFailure) { when (failure.reason) {
            Failure.TRANSPORT -> MessageSendResult.Retryable()
            Failure.NOT_ADMITTED -> MessageSendResult.SignInRequired
            else -> MessageSendResult.Unexpected()
        } }
        requireCurrent()
        val replacement = entry.after(result, clock.millis())
        val completed = saved.entries.mapNotNull { if (it.document == entry.document) replacement else it }
        persist(if (result == MessageSendResult.SignInRequired) completed.map {
            if (it.phase == MessagePhase.QUEUED) it.copy(phase = MessagePhase.SIGN_IN, nextAtEpochMillis = null) else it
        } else completed)
        if (result == MessageSendResult.Accepted) {
            taken = taken.filterNot { it.document == entry.document } +
                entry.copy(phase = MessagePhase.QUEUED, attempts = 0, nextAtEpochMillis = null, status = null)
        }
        if (result == MessageSendResult.SignInRequired) needsSignIn = true
        return true
    }

    private suspend fun expire() = persist(saved.entries.map { entry ->
        if (entry.phase in setOf(MessagePhase.QUEUED, MessagePhase.SIGN_IN) && entry.deadline() <= clock.millis())
            entry.copy(phase = MessagePhase.STOPPED, nextAtEpochMillis = null, status = null) else entry
    })

    private suspend fun fresh() {
        requireCurrent()
        val found = withContext(io) { store.read(saved.scope) }
        requireCurrent()
        if (found.generation != saved.generation || found.revision != saved.revision) throw MessageStoreUnavailable()
    }

    private suspend fun persist(entries: List<KeptMessage>) {
        requireCurrent()
        if (entries == saved.entries) return
        val next = try { withContext(io) { store.write(saved, entries) } }
            catch (cancelled: CancellationException) { throw cancelled }
            catch (_: MessageStoreUnavailable) {
                // A rename followed by a failed sync is indeterminate. Confirm only this exact write.
                withContext(io) { store.read(saved.scope) }.takeIf {
                    it.generation == saved.generation && it.entries == entries
                }
            }
        requireCurrent()
        saved = next ?: throw MessageStoreUnavailable()
    }

    private suspend fun requireCurrent() {
        currentCoroutineContext().ensureActive()
        if (!current() || broken) throw MessageStoreUnavailable()
    }

    private suspend fun <T> locked(action: suspend () -> T): T = gate.withLock {
        try { requireCurrent(); action() }
        catch (cancelled: CancellationException) { throw cancelled }
        catch (_: Exception) { broken = true; throw MessageStoreUnavailable() }
    }
}
