package agency.android.settings.members

import agency.android.client.node.Failure
import agency.android.client.node.NodeFailure
import agency.android.client.organization.Organizations
import agency.android.client.organization.members.MembersRead
import agency.android.client.organization.members.OrgPeople
import agency.android.client.reading.Failure as ReadFailure
import agency.android.client.reading.Missing
import agency.android.client.reading.MissingState
import agency.android.client.reading.Reading
import androidx.compose.runtime.*
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.withContext

/** The people of the orgs the owner can read: the org's id is the part of a read that may be missing. */
typealias MembersReading = Reading<List<OrgPeople>, String>

/** What the settings hold of the owner's reads (and the names of the orgs they are of), and the way to ask again after a failure. */
class MembersState(val reading: MembersReading, val orgNames: Map<String, String>, val retry: () -> Unit)

/**
 * The owner's read of each org's people, made when the settings are shown (and when the app returns to them) and never in the background. A refused org is left out; a failure that is not a
 * refusal keeps the read from being whole, so that no count is drawn from part of it. A sign-in end stops the reads for good. The reads belong to `session`: another one starts afresh.
 */
@Composable
fun rememberMembers(session: Any, load: () -> Organizations, reads: CoroutineContext = Dispatchers.IO): MembersState {
    var attempt by remember(session) { mutableIntStateOf(0) }
    var reading by remember(session) { mutableStateOf<MembersReading>(Reading.Loading) }
    var names by remember(session) { mutableStateOf(emptyMap<String, String>()) }
    var isEnded by remember(session) { mutableStateOf(false) }
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(session, attempt) {
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            if (!isEnded) {
                val answer = withContext(reads) { readMembers(load) }
                reading = answer.reading
                names = answer.orgNames
                if (answer.isEnded) isEnded = true
            }
        }
    }
    return MembersState(reading, names) { if (!isEnded) { reading = Reading.Loading; attempt++ } }
}

/** One read of every org of the account: the reading, the orgs' names, and whether the node ended the sign-in (the reads then stop). */
internal class MembersAnswer(val reading: MembersReading, val orgNames: Map<String, String>, val isEnded: Boolean)

internal suspend fun readMembers(load: () -> Organizations): MembersAnswer = coroutineScope {
    try {
        val organizations = load()
        val source = organizations.members
        val answers = if (source == null) emptyList() else organizations.organizations.map { async { it.id to source.read(it.id) } }.awaitAll()
        MembersAnswer(membersReadingOf(answers), organizations.organizations.associate { it.id to it.label },
            answers.any { (_, read) -> (read as? MembersRead.Failed)?.reason == Failure.NOT_ADMITTED })
    } catch (failure: NodeFailure) {
        MembersAnswer(Reading.Unreadable(listOf(ReadFailure(failure.reason.name, cause = failure))), emptyMap(), failure.reason == Failure.NOT_ADMITTED)
    }
}

/**
 * What the answers of the orgs make: whole when none failed (a refused org is not in it, and an owner of none has an empty one), unreadable when every readable
 * one failed, and in part when some did.
 */
internal fun membersReadingOf(answers: List<Pair<String, MembersRead>>): MembersReading {
    val ready = answers.mapNotNull { (it.second as? MembersRead.Ready)?.people }
    val failed = answers.mapNotNull { (org, read) -> (read as? MembersRead.Failed)?.let { org to it.reason } }
    return when {
        failed.isEmpty() -> Reading.Complete(ready)
        ready.isEmpty() -> Reading.Unreadable(failed.map { (org, reason) -> ReadFailure(reason.name, org) })
        else -> Reading.Partial(ready, failed.map { (org, reason) -> Missing(org, MissingState.Unreadable, reason.name) })
    }
}
