package agency.android.app.admission

/** Optional reader of the libraries of a request's page from the home node, supplied by an admitted node adapter. */
internal fun interface PageLibrariesHomeNode {
    /** The bytes of the library at [url], or null when the node does not give it; a failure is a [agency.android.client.node.NodeFailure]. */
    fun pageLibraryBytes(url: String): ByteArray?
}
