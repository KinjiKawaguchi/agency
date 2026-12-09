package agency.android.app.admission

/** Optional reader of what the home node says of itself, supplied by an admitted node adapter. */
internal fun interface NodeFactsHomeNode {
    /** The node's own version; a failure is a [agency.android.client.node.NodeFailure]. */
    fun nodeVersion(): String
}
