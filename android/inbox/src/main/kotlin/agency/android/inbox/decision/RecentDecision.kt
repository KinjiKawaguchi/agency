package agency.android.inbox.decision

import agency.android.client.text.*
import agency.android.inbox.InboxConditions
import agency.android.inbox.item.*

/** Stable UI identity, not an envelope id. The host owns the mapping to its retained signed envelope. */
data class DecisionCommand(val scope: DecisionScope, val session: String, val id: String, val response: ItemResponse)
data class DecisionAttempt(val command: DecisionCommand, val number: Int)
enum class DecisionPhase { PENDING, ACCEPTED, FAILED }

data class RecentDecision(
    val command: DecisionCommand, val item: RequestItem, val draft: ItemDraft,
    val phase: DecisionPhase = DecisionPhase.PENDING, val tries: Int = 1,
    val createdAt: String = java.time.Instant.now().toString(),
) {
    val response: ItemResponse get() = command.response
    val attempt: DecisionAttempt get() = DecisionAttempt(command, tries)
    val choiceLabel: String? get() = item.request.options.firstOrNull { it.key == response.choice }?.text?.let(::shownLabel)

    /** Match the web's recent group: failures stay visible; kind/author filters exclude decisions. */
    fun matches(conditions: InboxConditions): Boolean {
        if (phase == DecisionPhase.FAILED) return true
        if (conditions.kind != null || conditions.authors.isNotEmpty()) return false
        val key = response.key
        if (conditions.places.isNotEmpty() && key.org !in conditions.places && "${key.org}/${key.team}" !in conditions.places) return false
        return conditions.needle.isEmpty() || listOf(shownLabel(item.request.title), choiceLabel.orEmpty(),
            shownText(response.text), shownLabel(item.orgLabel), shownLabel(item.teamLabel))
            .any { it.contains(conditions.needle, ignoreCase = true) }
    }
}
