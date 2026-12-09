package agency.android.settings.history

import agency.android.client.node.Failure
import agency.android.client.node.NodeFailure
import agency.android.client.organization.Organizations
import agency.android.client.organization.history.HistoryPage
import agency.android.client.organization.history.HistoryRead
import agency.android.client.organization.history.OrgHistorySource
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

/** The first page of the history of each org the owner can read: the org's id is the part of a read that may be missing. */
typealias HistoryReading = Reading<List<HistoryPage>, String>

/** What the settings hold of the owner's reads of the history (the names of the orgs they are of, and the source of the later pages), and the way to ask again after a failure. */
class HistoryState(val reading: HistoryReading, val orgNames: Map<String, String>, val source: OrgHistorySource?, val retry: () -> Unit)

/**
 * The owner's read of the first page of each org's history, made when the settings are shown (and when the app returns to them) and never in the background. A refused org is left out; a failure
 * that is not a refusal keeps the read from being whole. A sign-in end stops the reads for good. The reads belong to `session`: another one starts afresh.
 */
@Composable
fun rememberHistory(session: Any, load: () -> Organizations, reads: CoroutineContext = Dispatchers.IO): HistoryState {
    var attempt by remember(session) { mutableIntStateOf(0) }
    var reading by remember(session) { mutableStateOf<HistoryReading>(Reading.Loading) }
    var names by remember(session) { mutableStateOf(emptyMap<String, String>()) }
    var source by remember(session) { mutableStateOf<OrgHistorySource?>(null) }
    var isEnded by remember(session) { mutableStateOf(false) }
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(session, attempt) {
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            if (!isEnded) {
                val answer = withContext(reads) { readHistory(load) }
                reading = answer.reading
                names = answer.orgNames
                source = answer.source
                if (answer.isEnded) isEnded = true
            }
        }
    }
    return HistoryState(reading, names, source) { if (!isEnded) { reading = Reading.Loading; attempt++ } }
}

internal class HistoryAnswer(val reading: HistoryReading, val orgNames: Map<String, String>, val source: OrgHistorySource?, val isEnded: Boolean)

internal suspend fun readHistory(load: () -> Organizations): HistoryAnswer = coroutineScope {
    try {
        val organizations = load()
        val source = organizations.history
        val answers = if (source == null) emptyList() else organizations.organizations.map { async { it.id to source.read(it.id, null) } }.awaitAll()
        HistoryAnswer(historyReadingOf(answers), organizations.organizations.associate { it.id to it.label }, source,
            answers.any { (_, read) -> (read as? HistoryRead.Failed)?.reason == Failure.NOT_ADMITTED })
    } catch (failure: NodeFailure) {
        HistoryAnswer(Reading.Unreadable(listOf(ReadFailure(failure.reason.name, cause = failure))), emptyMap(), null, failure.reason == Failure.NOT_ADMITTED)
    }
}

/** What the first pages of the orgs make: whole when none failed (a refused org is not in it), unreadable when every readable one failed, and in part when some did. */
internal fun historyReadingOf(answers: List<Pair<String, HistoryRead>>): HistoryReading {
    val ready = answers.mapNotNull { (it.second as? HistoryRead.Ready)?.page }
    val failed = answers.mapNotNull { (org, read) -> (read as? HistoryRead.Failed)?.let { org to it.reason } }
    return when {
        failed.isEmpty() -> Reading.Complete(ready)
        ready.isEmpty() -> Reading.Unreadable(failed.map { (org, reason) -> ReadFailure(reason.name, org) })
        else -> Reading.Partial(ready, failed.map { (org, reason) -> Missing(org, MissingState.Unreadable, reason.name) })
    }
}
