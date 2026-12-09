package agency.android.app.admission

import agency.android.client.notices.DestinationList

/** Optional reader of the places the home node sends notices to, supplied by an admitted node adapter. */
internal fun interface DestinationsHomeNode {
    /** The browsers and apps the node sends notices to; a failure is a [agency.android.client.node.NodeFailure]. */
    fun destinations(): DestinationList
}
