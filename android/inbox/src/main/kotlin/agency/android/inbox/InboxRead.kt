package agency.android.inbox

import agency.android.client.inbox.InboxSnapshot
import agency.android.client.node.NodeClient
import agency.android.client.node.NodeFailure
import agency.android.client.reading.Failure
import agency.android.client.reading.Reading
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

typealias InboxRead = Reading<InboxSnapshot, Nothing>

fun unreadableInbox(failure: NodeFailure): InboxRead =
    Reading.Unreadable(listOf(Failure(failure.reason.name, cause = failure)))

/** The caller owns admission and selection. All Client API calls run off the UI thread. */
@Composable
fun InboxRoute(client: NodeClient, onOpen: (InboxEntry) -> Unit, modifier: Modifier = Modifier) {
    key(client) {
        var attempt by remember { mutableIntStateOf(0) }
        var ui by remember { mutableStateOf(InboxListState()) }
        val state by produceState<InboxRead>(Reading.Loading, attempt) {
            value = Reading.Loading
            value = try { Reading.Complete(withContext(Dispatchers.IO) { client.inbox() }) }
                catch (failure: NodeFailure) { unreadableInbox(failure) }
        }
        InboxScreen(state, ui, onChange = { ui = it }, onRetry = { attempt++ }, onOpen = onOpen, modifier = modifier)
    }
}
