package agency.android.app.decisions

import agency.android.app.enrollment.KeyScope
import agency.android.app.signing.SigningContext
import agency.android.client.node.*
import agency.android.inbox.decision.*
import java.time.Clock
import kotlinx.coroutines.*
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

internal class SignedDecisionMaterial(val document: String, val publicKey: String)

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

    suspend fun submit(entry: RecentDecision, signInCompleted: Boolean = false): DecisionResult = gate.withLock {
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
    private suspend fun update(change: (List<KeptDecision>) -> List<KeptDecision>) = disk { store.update(scope, change) }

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
