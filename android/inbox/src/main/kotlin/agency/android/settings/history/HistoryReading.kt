package agency.android.settings.history

import agency.android.client.organization.Organizations
import agency.android.client.organization.history.HistoryPage
import agency.android.client.organization.history.HistoryRead
import agency.android.client.organization.history.OrgHistorySource
import agency.android.settings.owner.OwnerAnswer
import agency.android.settings.owner.OwnerRead
import agency.android.settings.owner.ownerReadingOf
import agency.android.settings.owner.readOwner
import agency.android.settings.owner.rememberOwnerReads
import agency.android.client.reading.Reading
import androidx.compose.runtime.Composable
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.Dispatchers

/** The first page of the history of each org the owner can read: the org's id is the part of a read that may be missing. */
typealias HistoryReading = Reading<List<HistoryPage>, String>

/**
 * What the settings hold of the owner's reads of the history (the names of the orgs they are of, and the source of the later pages), and the way to ask again after a failure. A later page that
 * answers a sign-in end says so through [end]: the reads stop for good, [isEnded] says so, and nothing offers to read again.
 */
class HistoryState(
    val reading: HistoryReading, val orgNames: Map<String, String>, val source: OrgHistorySource?, val isEnded: Boolean = false,
    val end: () -> Unit = {}, val retry: () -> Unit,
)

/** The owner's read of the first page of each org's history: the shared owner reads, asking `GET /api/orgs/{org}/history` of each org. */
@Composable
fun rememberHistory(session: Any, load: () -> Organizations, reads: CoroutineContext = Dispatchers.IO): HistoryState {
    val owner = rememberOwnerReads(session, load, { it.history }, { source, org -> source.read(org, null).owner() }, reads)
    return HistoryState(owner.reading, owner.orgNames, owner.source, owner.isEnded, owner.end, owner.retry)
}

internal typealias HistoryAnswer = OwnerAnswer<HistoryPage, OrgHistorySource>

internal suspend fun readHistory(load: () -> Organizations): HistoryAnswer = readOwner(load, { it.history }, { source, org -> source.read(org, null).owner() })

internal fun historyReadingOf(answers: List<Pair<String, HistoryRead>>): HistoryReading = ownerReadingOf(answers.map { (org, read) -> org to read.owner() })

private fun HistoryRead.owner(): OwnerRead<HistoryPage> = when (this) {
    is HistoryRead.Ready -> OwnerRead.Ready(page)
    HistoryRead.Denied -> OwnerRead.Denied
    is HistoryRead.Failed -> OwnerRead.Failed(reason)
}
