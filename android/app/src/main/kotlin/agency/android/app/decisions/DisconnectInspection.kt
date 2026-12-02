package agency.android.app.decisions

import agency.android.app.enrollment.KeyScope
import agency.android.inbox.decision.DecisionResult
import java.time.Clock
import kotlinx.coroutines.*

/** Only records for this admitted scope are counted; a failed read never supplies a number. */
internal suspend fun inspectKeptDecisions(store: DecisionStore, scope: KeyScope, clock: Clock,
    io: CoroutineDispatcher): Set<String>? = try {
    withContext(io) {
        store.read(scope).map { it.checked(scope, "disconnect-inspection", clock.instant()) }
            .filter { entry -> !entry.kept.expired(clock.instant()) &&
                (entry.recent.result is DecisionResult.Retryable || entry.recent.result is DecisionResult.Unexpected) }
            .map { it.kept.commandId }.toSet()
    }
} catch (cancelled: CancellationException) { throw cancelled }
catch (_: Exception) { null }
