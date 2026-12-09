package agency.android.app.admission

import agency.android.client.pairing.DecisionLog

/** Optional reader of the account's decision log, supplied by an admitted node adapter. */
internal fun interface DecisionLogHomeNode {
    /** The newest decisions the node holds for the account; a failure is a [agency.android.client.node.NodeFailure]. */
    fun decisionLog(): DecisionLog
}
