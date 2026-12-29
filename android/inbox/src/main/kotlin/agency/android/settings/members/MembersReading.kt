package agency.android.settings.members

import agency.android.client.organization.Organizations
import agency.android.client.organization.members.MembersRead
import agency.android.client.organization.members.OrgMembersSource
import agency.android.client.organization.members.OrgPeople
import agency.android.settings.owner.OwnerAnswer
import agency.android.settings.owner.OwnerRead
import agency.android.settings.owner.ownerReadingOf
import agency.android.settings.owner.readOwner
import agency.android.settings.owner.rememberOwnerReads
import agency.android.client.reading.Reading
import androidx.compose.runtime.Composable
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.Dispatchers

/** The people of the orgs the owner can read: the org's id is the part of a read that may be missing. */
typealias MembersReading = Reading<List<OrgPeople>, String>

/** What the settings hold of the owner's reads (and the names of the orgs they are of), the way to read again with them still shown, and the way to ask again after a failure. */
class MembersState(val reading: MembersReading, val orgNames: Map<String, String>, val refresh: () -> Unit = {}, val retry: () -> Unit)

/** The owner's read of each org's people: the shared owner reads, asking `GET /api/orgs/{org}/members` of each org. */
@Composable
fun rememberMembers(session: Any, load: () -> Organizations, reads: CoroutineContext = Dispatchers.IO): MembersState {
    val owner = rememberOwnerReads(session, load, { it.members }, { source, org -> source.read(org).owner() }, reads)
    return MembersState(owner.reading, owner.orgNames, owner.refresh, owner.retry)
}

internal typealias MembersAnswer = OwnerAnswer<OrgPeople, OrgMembersSource>

internal suspend fun readMembers(load: () -> Organizations): MembersAnswer = readOwner(load, { it.members }, { source, org -> source.read(org).owner() })

internal fun membersReadingOf(answers: List<Pair<String, MembersRead>>): MembersReading = ownerReadingOf(answers.map { (org, read) -> org to read.owner() })

private fun MembersRead.owner(): OwnerRead<OrgPeople> = when (this) {
    is MembersRead.Ready -> OwnerRead.Ready(people)
    MembersRead.Denied -> OwnerRead.Denied
    is MembersRead.Failed -> OwnerRead.Failed(reason)
}
