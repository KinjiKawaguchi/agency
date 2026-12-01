package agency.android.inbox

import agency.android.client.inbox.InboxSnapshot
import agency.android.client.node.NodeClient
import agency.android.client.node.NodeFailure
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

sealed interface InboxRead {
    data object Loading : InboxRead
    data class Ready(val snapshot: InboxSnapshot) : InboxRead
    data class Failed(val failure: NodeFailure) : InboxRead
}

/** The caller owns admission and selection. All Client API calls run off the UI thread. */
@Composable
fun InboxRoute(client: NodeClient, onOpen: (InboxEntry) -> Unit, modifier: Modifier = Modifier) {
    key(client) {
        var attempt by remember { mutableIntStateOf(0) }
        var ui by remember { mutableStateOf(InboxListState()) }
        val state by produceState<InboxRead>(InboxRead.Loading, attempt) {
            value = InboxRead.Loading
            value = try { InboxRead.Ready(withContext(Dispatchers.IO) { client.inbox() }) }
                catch (failure: NodeFailure) { InboxRead.Failed(failure) }
        }
        InboxScreen(state, ui, onChange = { ui = it }, onRetry = { attempt++ }, onOpen = onOpen, modifier = modifier)
    }
}
