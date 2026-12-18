package agency.android.settings.history

import agency.android.client.node.Failure
import agency.android.client.organization.Organizations
import agency.android.client.organization.history.HistoryEntry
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

/** The whole history of each org the owner can read, oldest first as the node gives it: the org's id is the part of a read that may be missing. */
typealias HistoryReading = Reading<List<HistoryPage>, String>

/** The pages one org's history is read in at most: a node that keeps saying there are more is not read for ever. The web and the Apple app read as many. */
internal const val HISTORY_MOST_PAGES = 25

/** What the settings hold of the owner's reads of the history (the names of the orgs they are of), and the way to ask again after a failure. */
class HistoryState(val reading: HistoryReading, val orgNames: Map<String, String>, val retry: () -> Unit)

/** The owner's read of each org's whole history: the shared owner reads, asking `GET /api/orgs/{org}/history` of each org a page after the other. */
@Composable
fun rememberHistory(session: Any, load: () -> Organizations, reads: CoroutineContext = Dispatchers.IO): HistoryState {
    val owner = rememberOwnerReads(session, load, { it.history }, { source, org -> readWholeHistory(source, org).owner() }, reads)
    return HistoryState(owner.reading, owner.orgNames, owner.retry)
}

internal typealias HistoryAnswer = OwnerAnswer<HistoryPage, OrgHistorySource>

internal suspend fun readHistory(load: () -> Organizations): HistoryAnswer = readOwner(load, { it.history }, { source, org -> readWholeHistory(source, org).owner() })

internal fun historyReadingOf(answers: List<Pair<String, HistoryRead>>): HistoryReading = ownerReadingOf(answers.map { (org, read) -> org to read.owner() })

/**
 * Every version of [org] the node keeps, oldest first: the node pages from the oldest only, and the screen lists the versions newest first, so the pages are read one after the other, each after the
 * last version held, until the node says there are no more or [mostPages] were read. A page that is of another org or does not continue the versions held (an empty one included) fails the read, and
 * never reads as the end; a refusal or a failure of any page is the read's.
 */
internal fun readWholeHistory(source: OrgHistorySource, org: String, mostPages: Int = HISTORY_MOST_PAGES): HistoryRead =
    readFrom(source, org, after = null, held = emptyList(), pagesLeft = mostPages)

private tailrec fun readFrom(source: OrgHistorySource, org: String, after: Long?, held: List<HistoryEntry>, pagesLeft: Int): HistoryRead {
    val read = source.read(org, after)
    if (read !is HistoryRead.Ready) return read
    val page = read.page
    val continues = page.org == org && (after == null || page.entries.firstOrNull()?.version == after + 1)
    if (!continues) return HistoryRead.Failed(Failure.REJECTED)
    val all = held + page.entries
    val last = page.entries.lastOrNull()?.version
    if (!page.more || last == null || pagesLeft <= 1) return HistoryRead.Ready(HistoryPage(org, all, page.more))
    return readFrom(source, org, last, all, pagesLeft - 1)
}

private fun HistoryRead.owner(): OwnerRead<HistoryPage> = when (this) {
    is HistoryRead.Ready -> OwnerRead.Ready(page)
    HistoryRead.Denied -> OwnerRead.Denied
    is HistoryRead.Failed -> OwnerRead.Failed(reason)
}
