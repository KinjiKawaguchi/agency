package agency.android.app.desk

import agency.android.client.held.HeldNames
import agency.android.inbox.snapshotSoFar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.produceState
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/**
 * The names and present values the held changes refer to, read from the admitted node's org reads for the orgs that hold a change that needs them. `NONE` when no change does or the node
 * says nothing; `null` while they are being read for the first time, so that a change is not said with ids that a moment later become names (the node's own words stand until then).
 */
@Composable
internal fun rememberHeldNames(state: HostState): HeldNames? {
    val changes = state.read.snapshotSoFar()?.me?.rootChanges.orEmpty().map { it.fields }
    val home = state.organizations
    if (home == null || changes.none { HeldNames.needsNames(it.kind) }) return HeldNames.NONE
    return produceState<HeldNames?>(null, home, changes) {
        value = withContext(Dispatchers.IO) { runCatching { HeldNames.read(home.organizations(), changes) }.getOrDefault(HeldNames.NONE) }
    }.value
}
