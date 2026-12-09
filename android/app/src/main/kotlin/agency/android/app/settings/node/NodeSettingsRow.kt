package agency.android.app.settings.node

import agency.android.app.desk.HostState
import agency.android.client.reading.Reading
import agency.android.settings.SettingsRow
import agency.android.settings.SettingsWords
import agency.android.settings.node.NodeFactsPane
import java.net.URI

/**
 * The home node's row, for a member whose node can say its version. Whether the node answers is the inbox read the host already made:
 * only a whole one says it does, a bar stands while it is read, and any other says it could not be read.
 */
internal fun nodeSettingsRow(state: HostState, words: SettingsWords): SettingsRow? {
    val facts = state.nodeFacts ?: return null
    val address = state.address?.let(::hostOf) ?: return null
    val connected: Reading<String, Nothing> = when (state.read) {
        is Reading.Complete -> Reading.Complete(words.text("values.connected"))
        Reading.Loading -> Reading.Loading
        is Reading.Partial, is Reading.Unreadable -> Reading.Unreadable(emptyList())
    }
    return SettingsRow("node", words.text("rows.node"), words.text("about.node"), connected) {
        NodeFactsPane(address, rememberNodeVersion(facts), connected, words)
    }
}

/** The host (and port) of the node's origin, or nothing when the address does not have one. */
internal fun hostOf(origin: String): String? = runCatching { URI(origin).authority }.getOrNull()?.takeIf { it.isNotEmpty() }
