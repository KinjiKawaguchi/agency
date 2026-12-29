package agency.android.settings.owner

import agency.android.client.node.Failure
import agency.android.client.node.NodeFailure
import agency.android.client.organization.Organizations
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

/** What the node answers the owner's read of one org: the answer, that it is not the viewer's to read (the org is left out), or a failure. */
sealed interface OwnerRead<out T> {
    data class Ready<T>(val value: T) : OwnerRead<T>
    data object Denied : OwnerRead<Nothing>
    data class Failed(val reason: Failure) : OwnerRead<Nothing>
}

/** The answers of the orgs the owner can read: the org's id is the part of a read that may be missing. */
typealias OwnerReading<T> = Reading<List<T>, String>

/** One read of every org: the reading, the orgs' names, the source of later reads, and whether the node ended the sign-in. */
class OwnerAnswer<T, S>(val reading: OwnerReading<T>, val orgNames: Map<String, String>, val source: S?, val isEnded: Boolean)

/**
 * What the settings hold of an owner's reads, and the way to ask again after a failure, and to say that a read made later ended the sign-in. [refresh] reads again with what was read still shown,
 * for after something the owner did.
 */
class OwnerReads<T, S>(
    val reading: OwnerReading<T>, val orgNames: Map<String, String>, val source: S?, val isEnded: Boolean,
    val retry: () -> Unit, val end: () -> Unit, val refresh: () -> Unit,
)

/**
 * The owner's read of each org (the people, the history), made when the settings are shown and again when the app returns to them, never in the background and never polled. A refused org is left
 * out; a failure that is not a refusal keeps the read from being whole. A sign-in end, found by any read of the orgs or said by a read made later ([OwnerReads.end]), stops the reads for good and a
 * retry asks nothing. The reads belong to `session`: another one starts afresh, and the answer of the old one is not shown while the new one is read.
 */
@Composable
fun <T, S : Any> rememberOwnerReads(
    session: Any, load: () -> Organizations, sourceOf: (Organizations) -> S?, readOf: (S, String) -> OwnerRead<T>, reads: CoroutineContext = Dispatchers.IO,
): OwnerReads<T, S> {
    var attempt by remember(session) { mutableIntStateOf(0) }
    var reading by remember(session) { mutableStateOf<OwnerReading<T>>(Reading.Loading) }
    var names by remember(session) { mutableStateOf(emptyMap<String, String>()) }
    var source by remember(session) { mutableStateOf<S?>(null) }
    var isEnded by remember(session) { mutableStateOf(false) }
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(session, attempt) {
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            if (!isEnded) {
                val answer = withContext(reads) { readOwner(load, sourceOf, readOf) }
                reading = answer.reading
                names = answer.orgNames
                source = answer.source
                if (answer.isEnded) isEnded = true
            }
        }
    }
    return OwnerReads(reading, names, source, isEnded, { if (!isEnded) { reading = Reading.Loading; attempt++ } }, { isEnded = true }, { attempt++ })
}

internal suspend fun <T, S : Any> readOwner(load: () -> Organizations, sourceOf: (Organizations) -> S?, readOf: (S, String) -> OwnerRead<T>): OwnerAnswer<T, S> = coroutineScope {
    try {
        val organizations = load()
        val source = sourceOf(organizations)
        val answers = if (source == null) emptyList<Pair<String, OwnerRead<T>>>()
            else organizations.organizations.map { async { it.id to readOf(source, it.id) } }.awaitAll()
        OwnerAnswer(ownerReadingOf(answers), organizations.organizations.associate { it.id to it.label }, source,
            answers.any { (_, read) -> (read as? OwnerRead.Failed)?.reason == Failure.NOT_ADMITTED })
    } catch (failure: NodeFailure) {
        OwnerAnswer(Reading.Unreadable<String>(listOf(ReadFailure<String>(failure.reason.name, cause = failure))), emptyMap(), null, failure.reason == Failure.NOT_ADMITTED)
    }
}

/** What the answers of the orgs make: whole when none failed (a refused org is not in it), unreadable when every readable one failed, and in part when some did. */
fun <T> ownerReadingOf(answers: List<Pair<String, OwnerRead<T>>>): OwnerReading<T> {
    val ready = answers.mapNotNull { (it.second as? OwnerRead.Ready)?.value }
    val failed = answers.mapNotNull { (org, read) -> (read as? OwnerRead.Failed)?.let { org to it.reason } }
    return when {
        failed.isEmpty() -> Reading.Complete(ready)
        ready.isEmpty() -> Reading.Unreadable(failed.map { (org, reason) -> ReadFailure(reason.name, org) })
        else -> Reading.Partial(ready, failed.map { (org, reason) -> Missing(org, MissingState.Unreadable, reason.name) })
    }
}
