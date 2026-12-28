package agency.android.app.settings.node

import agency.android.app.desk.HostState
import agency.android.client.reading.Reading
import agency.android.settings.SettingsRow
import agency.android.settings.SettingsWords
import agency.android.settings.node.NodeFactsPane
import java.net.URI

/**
 * The home node's row, for whoever is connected, a guest too: it holds the one way to another home node. The version is asked only of a node
 * that can say it, and not for a guest. Whether the node answers is the inbox read the host already made: only a whole one says it does, a bar
 * stands while it is read, and any other says it could not be read.
 */
internal fun nodeSettingsRow(state: HostState, words: SettingsWords, onChangeHome: () -> Unit): SettingsRow? {
    val origin = state.address ?: return null
    val address = hostOf(origin) ?: origin
    val connected: Reading<String, Nothing> = when (state.read) {
        // A whole answer that a later read failed to replace says nothing of the node now.
        is Reading.Complete -> if (state.read.refreshFailed == null) Reading.Complete(words.text("values.connected"))
            else Reading.Unreadable(emptyList())
        Reading.Loading -> Reading.Loading
        is Reading.Partial, is Reading.Unreadable -> Reading.Unreadable(emptyList())
    }
    return SettingsRow("node", words.text("rows.node"), words.text("about.node"), connected) {
        NodeFactsPane(address, state.nodeFacts?.let { rememberNodeVersion(it) }, connected, words, onChangeHome)
    }
}

/** The host (and port) of the node's origin, or nothing when the address does not have one. */
internal fun hostOf(origin: String): String? = runCatching { URI(origin).authority }.getOrNull()?.takeIf { it.isNotEmpty() }
