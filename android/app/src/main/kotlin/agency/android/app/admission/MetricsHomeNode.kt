package agency.android.app.admission

import agency.android.client.metrics.MetricsRead

/** Optional reader of the home node's own measurements of itself, supplied by an admitted node adapter. */
internal fun interface MetricsHomeNode {
    /** The measurements of the last `days` days (one of the periods the screens offer); a failure is a [agency.android.client.node.NodeFailure]. */
    fun metrics(days: Int): MetricsRead
}
