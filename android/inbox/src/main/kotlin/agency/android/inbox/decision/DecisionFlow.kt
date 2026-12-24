package agency.android.inbox.decision

import agency.android.client.inbox.RequestKey
import agency.android.inbox.item.*
import java.util.UUID
import java.time.Instant

/** A host must use the canonical home-node identity and the authenticated account. */
data class DecisionScope(val node: String, val account: String)

data class DecisionConfirmation(val item: RequestItem, val response: ItemResponse, val draft: ItemDraft)
data class DecisionStep(val state: DecisionFlow, val attempt: DecisionAttempt? = null)

/** Immutable, in-memory UI state. Signing and durable envelope retention belong to the host. */
data class DecisionFlow(
    val scope: DecisionScope,
    val session: String = UUID.randomUUID().toString(),
    val confirmBefore: Boolean = true,
    val selected: RequestKey? = null,
    val drafts: Map<RequestKey, ItemDraft> = emptyMap(),
    val watches: Map<RequestKey, ExplanationWatch> = emptyMap(),
    val confirmation: DecisionConfirmation? = null,
    val recent: List<RecentDecision> = emptyList(),
) {
    fun draft(item: RequestItem): ItemDraft = drafts[item.key] ?: ItemDraft(item.key)
    fun held(item: RequestItem): Boolean = watches[item.key]?.held(item) == true
    fun hasDecided(item: RequestItem): Boolean = recent.hides(item.key, item.request)

    fun open(item: RequestItem): DecisionFlow = if (item.accountId != scope.account || hasDecided(item)) this
        else observe(item).copy(selected = item.key, confirmation = null)

    fun observe(item: RequestItem): DecisionFlow {
        if (item.accountId != scope.account) return this
        val watch = watches[item.key] ?: ExplanationWatch(item.explanationStamp())
        val valid = confirmation?.takeIf { it.item.sameDecisionBasis(item) && !watch.held(item) }
        return copy(watches = watches + (item.key to watch), confirmation = valid)
    }

    fun edit(item: RequestItem, draft: ItemDraft): DecisionFlow =
        if (item.accountId != scope.account || draft.key != item.key || hasDecided(item)) this
        else copy(drafts = drafts + (item.key to draft), confirmation = null)

    fun acknowledge(item: RequestItem): DecisionFlow {
        if (item.accountId != scope.account) return this
        val watch = watches[item.key] ?: return this
        return copy(watches = watches + (item.key to watch.acknowledge(item)), confirmation = null)
    }

    fun request(item: RequestItem, response: ItemResponse, ready: Boolean): DecisionStep {
        val current = observe(item)
        if (!current.canSubmit(item, response, ready)) return DecisionStep(current.copy(confirmation = null))
        val watch = current.watches.getValue(item.key)
        if (current.confirmBefore || watch.forceConfirmation) {
            return DecisionStep(current.copy(confirmation = DecisionConfirmation(item, response, current.draft(item)),
                watches = current.watches + (item.key to watch.copy(forceConfirmation = false))))
        }
        return current.enqueue(item, response)
    }

    fun confirm(item: RequestItem, ready: Boolean, skipNext: Boolean): DecisionStep {
        val expected = confirmation ?: return DecisionStep(this)
        val current = observe(item)
        if (current.confirmation != expected || !current.canSubmit(item, expected.response, ready)) {
            return DecisionStep(current.copy(confirmation = null))
        }
        return current.copy(confirmBefore = current.confirmBefore && !skipNext).enqueue(item, expected.response)
    }

    private fun canSubmit(item: RequestItem, response: ItemResponse, ready: Boolean): Boolean =
        ready && item.accountId == scope.account && selected == item.key && !hasDecided(item) && !held(item) &&
            (response == item.response(draft(item)) || response == item.response(draft(item), commentOnly = true))

    private fun enqueue(item: RequestItem, response: ItemResponse): DecisionStep {
        val command = DecisionCommand(scope, session, UUID.randomUUID().toString(), response, item.notes(response))
        val entry = RecentDecision(command, item, draft(item))
        // The words are with the decision now: a request that stays listed (after a comment) is written on afresh.
        return DecisionStep(copy(confirmation = null, selected = null, drafts = drafts - item.key, recent = listOf(entry) + recent), entry.attempt)
    }

    /** Retry the same command; the host must reuse its signed envelope, never sign a second decision. */
    fun retry(id: String, ready: Boolean, now: Instant = Instant.now(), signInCompleted: Boolean = false): DecisionStep {
        val current = expire(now)
        val entry = current.recent.firstOrNull { it.command.id == id } ?: return DecisionStep(current)
        if (!ready || entry.result !is DecisionResult.Retryable) return DecisionStep(current)
        if (entry.result.kind == RetryKind.SIGN_IN && !signInCompleted) return DecisionStep(current)
        val next = entry.copy(result = null, tries = entry.tries + 1, nextTryAt = null)
        return DecisionStep(current.copy(recent = current.recent.map { if (it == entry) next else it }), next.attempt)
    }

    fun complete(attempt: DecisionAttempt, result: DecisionResult, now: Instant = Instant.now()): DecisionFlow {
        if (attempt.command.scope != scope || attempt.command.session != session) return this
        return copy(recent = recent.map { entry ->
            if (entry.attempt != attempt || entry.phase != DecisionPhase.PENDING) entry
            else entry.withResult(result, now)
        })
    }

    /** A cancelled or failed signing operation returns to the same draft without claiming delivery. */
    fun notSent(attempt: DecisionAttempt): DecisionFlow {
        if (attempt.command.scope != scope || attempt.command.session != session) return this
        val entry = recent.firstOrNull { it.attempt == attempt && it.phase == DecisionPhase.PENDING } ?: return this
        return copy(recent = recent - entry, drafts = givenBack(entry), selected = entry.response.key)
    }

    /** Expiry never signs again; discard restores the draft for a fresh owner action. */
    fun expire(now: Instant): DecisionFlow = copy(recent = recent.map { entry ->
        val at = entry.signedAt
        if (entry.result is DecisionResult.Retryable && at != null && decisionExpired(at, now))
            entry.copy(result = DecisionResult.Expired) else entry
    })

    fun discard(id: String): DecisionFlow {
        val entry = recent.firstOrNull { it.command.id == id && it.needsAttention } ?: return this
        return copy(recent = recent - entry, drafts = givenBack(entry))
    }

    private fun givenBack(entry: RecentDecision): Map<RequestKey, ItemDraft> =
        drafts + (entry.response.key to entry.draft.givenBack(drafts[entry.response.key]))
}
