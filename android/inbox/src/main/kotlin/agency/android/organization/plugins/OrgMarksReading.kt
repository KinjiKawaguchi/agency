package agency.android.organization.plugins

import agency.android.client.node.*
import agency.android.client.organization.plugins.*
import androidx.compose.runtime.*
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.*

/**
 * The units the tree marks, by org: what the node said at the last read of each org, and nothing for an org not read yet, refused or failed (an absent mark claims nothing, and an old one
 * is never left as the current state: a later failure, refusal or end of the sign-in clears it). Marks are kept for the org they were read for, so that the same unit id in another org is another unit.
 * Each org is read when the tree is shown and every 30 seconds while it is, never in the background; a refusal stops that org, the end of the sign-in stops every org, and
 * what is read under a source or a list of orgs that has been replaced is never shown.
 */
@Composable
internal fun rememberOrgMarks(source: OrgMarks?, orgs: List<String>, reads: CoroutineContext = Dispatchers.IO): Map<String, Set<String>> {
    var marks by remember(source, orgs) { mutableStateOf(emptyMap<String, Set<String>>()) }
    var stopped by remember(source, orgs) { mutableStateOf(emptySet<String>()) }
    var isEnded by remember(source, orgs) { mutableStateOf(false) }
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(source, orgs, lifecycle) {
        if (source == null || orgs.isEmpty()) return@LaunchedEffect
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            while (isActive && !isEnded) {
                for (org in orgs) {
                    if (isEnded || org in stopped) continue
                    val answer = withContext(reads) { try { source.read(org) } catch (failure: NodeFailure) { MarksRead.Failed(failure.reason) } }
                    when {
                        answer is MarksRead.Ready && answer.org == org -> marks = marks + (org to answer.units)
                        answer == MarksRead.Denied -> { stopped = stopped + org; marks = marks - org }
                        answer == MarksRead.Failed(Failure.NOT_ADMITTED) -> { isEnded = true; marks = emptyMap() }
                        else -> marks = marks - org
                    }
                }
                if (!isEnded) delay(30_000)
            }
        }
    }
    return marks
}
