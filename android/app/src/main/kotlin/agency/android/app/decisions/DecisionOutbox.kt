package agency.android.app.decisions

import agency.android.app.enrollment.KeyScope
import agency.android.app.signing.SigningContext
import agency.android.client.inbox.RequestKey
import agency.android.client.node.*
import agency.android.inbox.decision.*
import java.time.Clock
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

internal class SignedDecisionMaterial(val document: String, val publicKey: String)

/** How often a held decision looks again when no record changed: the one ahead of it can stop by its age alone. */
internal const val HELD_LOOK_AGAIN_MILLIS = 60_000L

/** One controller per admitted home/account session. No timer or background sender outlives that session. */
internal class DecisionOutbox(
    private val scope: KeyScope, private val session: String, private val store: DecisionStore,
    private val current: () -> Boolean,
    private val authorized: suspend (CheckedDecision) -> Boolean,
    private val sign: suspend (RecentDecision) -> SignedDecisionMaterial,
    private val send: suspend (CheckedDecision) -> DecisionReply,
    private val clock: Clock = Clock.systemUTC(), private val io: CoroutineDispatcher = Dispatchers.IO,
) {
    private val gate = Mutex()
    private var discarded: Set<String> = emptySet()
    private var finished: Map<String, Pair<Int, DecisionResult>> = emptyMap()
    private var broken = false
    /** Moves each time the kept records change, so that a decision held behind one of them looks again. */
    private val changes = MutableStateFlow(0)

    suspend fun inspectDisconnect(complete: (Set<String>?) -> Unit) = gate.withLock {
        currentCoroutineContext().ensureActive()
        if (!current()) throw CancellationException()
        val ids = inspectKeptDecisions(store, scope, clock, io)
        currentCoroutineContext().ensureActive()
        if (!current()) throw CancellationException()
        complete(ids)
    }

    suspend fun restore(): List<RecentDecision> = gate.withLock {
        requireCurrent()
        val entries = read().map { it.checked(scope, session, clock.instant()).recent }
        requireCurrent()
        entries
    }

    /**
     * Signs and keeps the decision at once, and sends it once no answer kept before it on the same request is still on its way, so that the node gets a
     * comment and the decision after it in the order they were written (spec/answer-order). The wait holds no other decision.
     */
    suspend fun submit(entry: RecentDecision, signInCompleted: Boolean = false): DecisionResult {
        var wasHeld = false
        while (true) {
            val seen = changes.value
            attempt(entry, signInCompleted, wasHeld)?.let { return it }
            wasHeld = true
            withTimeoutOrNull(HELD_LOOK_AGAIN_MILLIS) { changes.first { it != seen } }
        }
    }

    /** One try; none while the decision is held behind an earlier one. */
    private suspend fun attempt(entry: RecentDecision, signInCompleted: Boolean, wasHeld: Boolean): DecisionResult? = gate.withLock {
        // Taken away while it waited (its key is no longer paired): the row is gone, and there is nothing to send or to tell.
        if (wasHeld && entry.command.id in discarded) throw CancellationException()
        requireCommand(entry.command)
        val id = entry.command.id
        finished[id]?.let { (number, result) ->
            if (entry.tries <= number || result !is DecisionResult.Retryable) return@withLock result
        }
        val saved = read().firstOrNull { it.commandId == id }
        val checked = if (saved == null) create(entry) else saved.checked(scope, session, clock.instant())
        require(checked.recent.command == entry.command)
        val previous = checked.recent.result
        val result = when {
            previous !is DecisionResult.Retryable -> checkNotNull(previous)
            previous.kind == RetryKind.SIGN_IN && !signInCompleted -> previous
            isHeld(checked) -> return@withLock null
            else -> deliver(checked)
        }
        requireCurrent()
        update { entries ->
            require(entries.any { it.commandId == id && it.document == checked.kept.document })
            if (result == DecisionResult.Accepted) entries.filterNot { it.commandId == id }
            else entries.map { if (it.commandId == id) checked.kept.completed(result) else it }
        }
        finished = finished + (id to (entry.tries to result))
        result
    }

    /** A fresh admitted pairing list is authoritative; unavailable reads must not call this. */
    suspend fun removeUnpaired(contexts: Map<String, SigningContext>): Set<String> = gate.withLock {
        requireCurrent()
        val removed = read().map { it.checked(scope, session, clock.instant()) }.filter { entry ->
            val context = contexts[entry.recent.response.key.org]
            context == null || context.deviceId != entry.signer || context.publicKey != entry.kept.publicKey
        }.map { it.kept.commandId }.toSet()
        if (removed.isNotEmpty()) update { entries -> entries.filterNot { it.commandId in removed } }
        discarded = discarded + removed
        finished = finished - removed
        removed
    }

    /** Completion means the durable record is gone; stale callbacks can never sign it again. */
    suspend fun discard(command: DecisionCommand) = gate.withLock {
        requireCommand(command)
        require(finished[command.id]?.second != DecisionResult.Accepted)
        update { entries -> entries.filterNot { it.commandId == command.id } }
        discarded = discarded + command.id
        finished = finished - command.id
    }

    /** The records are kept in the order written. One that stopped, or grew too old, holds nothing: it is not sent again. */
    private suspend fun isHeld(checked: CheckedDecision): Boolean = read().takeWhile { it.commandId != checked.kept.commandId }
        .filter { RequestKey(it.view.org, it.view.team, it.view.request.id) == checked.recent.response.key }
        .any { it.checked(scope, session, clock.instant()).recent.result is DecisionResult.Retryable }

    private suspend fun create(entry: RecentDecision): CheckedDecision {
        require(entry.tries == 1)
        val signed = sign(entry)
        requireCurrent()
        val kept = KeptDecision.signed(entry, signed.document, signed.publicKey)
        val checked = kept.checked(scope, session, clock.instant())
        // Persistence is a precondition of delivery, including the first attempt.
        try {
            update { entries ->
                require(entries.none { it.commandId == kept.commandId })
                entries + kept
            }
        } catch (_: OutboxUnavailable) { throw DecisionNotKept() }
        requireCurrent()
        return checked
    }

    private suspend fun deliver(checked: CheckedDecision): DecisionResult {
        requireCurrent()
        return try {
            if (!authorized(checked)) return DecisionResult.Unexpected()
            requireCurrent()
            require(read().any { it.commandId == checked.kept.commandId && it.document == checked.kept.document })
            if (checked.kept.checked(scope, session, clock.instant()).recent.result == DecisionResult.Expired)
                return DecisionResult.Expired
            val response = send(checked)
            requireCurrent()
            if (response.status in 200..299) DecisionResult.Accepted
            else decisionHttpFailure(response.status, response.reason, checked.signedAt, response.retryAfterSeconds)
        } catch (cancelled: CancellationException) { throw cancelled }
        catch (failure: NodeFailure) {
            when (failure.reason) {
                Failure.TRANSPORT -> DecisionResult.Retryable(checked.signedAt)
                Failure.NOT_ADMITTED -> DecisionResult.Retryable(checked.signedAt, kind = RetryKind.SIGN_IN)
                else -> DecisionResult.Unexpected()
            }
        }
    }

    private suspend fun read(): List<KeptDecision> = disk { store.read(scope) }
    private suspend fun update(change: (List<KeptDecision>) -> List<KeptDecision>) {
        disk { store.update(scope, change) }
        changes.update { it + 1 }
    }

    private suspend fun <T> disk(block: () -> T): T = try {
        requireCurrent()
        withContext(io) { block() }
    } catch (cancelled: CancellationException) { throw cancelled }
    catch (_: Exception) { broken = true; throw OutboxUnavailable() }

    private suspend fun requireCommand(command: DecisionCommand) {
        requireCurrent()
        require(command.scope == DecisionScope(scope.origin, scope.account) && command.session == session)
        require(command.id !in discarded)
    }

    private suspend fun requireCurrent() {
        currentCoroutineContext().ensureActive()
        if (!current() || broken) throw OutboxUnavailable()
    }
}
