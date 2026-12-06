package agency.android.inbox

import agency.android.client.inbox.InboxSnapshot
import agency.android.client.inbox.TeamSnapshot
import agency.android.client.node.NodeClient
import agency.android.client.node.NodeFailure
import agency.android.client.reading.Failure
import agency.android.client.reading.Missing
import agency.android.client.reading.MissingState
import agency.android.client.reading.Reading
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/**
 * What the inbox has of the node's answer. A team the node could not read leaves the answer [Reading.Partial], naming
 * that team: its requests are not in the snapshot, so no count and no empty line is true of it.
 */
typealias InboxReading = Reading<InboxSnapshot, TeamSnapshot>

/** The snapshot the node answered: whole, or partial with the teams it could not read named. */
fun inboxReading(snapshot: InboxSnapshot): InboxReading {
    val missing = snapshot.teams.mapNotNull { team ->
        team.source.error?.let { Missing(team, MissingState.Unreadable, it) }
    }
    return if (missing.isEmpty()) Reading.Complete(snapshot) else Reading.Partial(snapshot, missing)
}

/** A read of the inbox that failed whole. */
fun inboxFailure(failure: NodeFailure): InboxReading =
    Reading.Unreadable(listOf(Failure(failure.message ?: failure.reason.name, cause = failure)))

/**
 * The snapshot as far as it was read, whole or partial: for finding a request or an org in it, never for a count or
 * an empty line, which [Reading.Complete] alone gives.
 */
fun InboxReading.snapshotSoFar(): InboxSnapshot? = when (this) {
    is Reading.Complete -> value
    is Reading.Partial -> readSoFar
    else -> null
}

/** The caller owns admission and selection. All Client API calls run off the UI thread. */
@Composable
fun InboxRoute(client: NodeClient, onOpen: (InboxEntry) -> Unit, modifier: Modifier = Modifier) {
    key(client) {
        var attempt by remember { mutableIntStateOf(0) }
        var ui by remember { mutableStateOf(InboxListState()) }
        val state by produceState<InboxReading>(Reading.Loading, attempt) {
            value = Reading.Loading
            value = try { inboxReading(withContext(Dispatchers.IO) { client.inbox() }) }
                catch (failure: NodeFailure) { inboxFailure(failure) }
        }
        InboxScreen(state, ui, onChange = { ui = it }, onRetry = { attempt++ }, onOpen = onOpen, modifier = modifier)
    }
}
