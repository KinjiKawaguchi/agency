package agency.android.client.organization.members

import agency.android.client.node.Failure
import java.time.Instant

enum class MemberRole { MEMBER, ANSWERER }

/** The kind of key a device signs with: a browser's or the command line's, or a phone's or app's. */
enum class KeyKind { ED25519, P256 }

/** A key held by one of a member's clients: its name and kind, and when it was added. Never the key itself. */
data class MemberDevice(val id: String, val label: String, val keyKind: KeyKind, val addedAt: Instant)

data class OrgMember(
    val id: String, val label: String, val role: MemberRole, val department: String?, val isHosted: Boolean,
    /** For a hosted member only: whether a sign-in is set for it on the node. Never the address. */
    val hasSignIn: Boolean?, val devices: List<MemberDevice>,
)

/** A seat no one has taken yet, or an external party: what to ask them about and the members who answer for them. `unit` is the unit a seat is placed in, in an org written in units. */
data class OrgParty(val id: String, val label: String, val department: String?, val askAbout: List<String>, val answeredBy: List<String>, val unit: String? = null)

/** An account that only runs teams: it is no person. */
data class MemberNode(val id: String, val label: String)

/** A change that waits for the root key's node to sign it: the node's own words for it (`what`, English), when it arrived, and the fields a screen words it from (agency#3829). */
data class HeldChange(val id: String, val what: String, val receivedAt: Instant, val fields: agency.android.client.held.HeldFields? = null)

/**
 * What the node says of one org's people (`GET /api/orgs/{org}/members`), the owner's alone. `held` and `nodes` are empty when there are none. `agents` is the count of the org's agents,
 * from its chart: `null` when the node draws no chart of an org written in units, which is a count that is not known, not none. `unitLabels` are the names of the chart's units by id:
 * `null` when the chart could not be read, which is names that are not known.
 */
data class OrgPeople(
    val org: String, val members: List<OrgMember>, val seats: List<OrgParty>, val externals: List<OrgParty>,
    val held: List<HeldChange> = emptyList(), val nodes: List<MemberNode> = emptyList(), val agents: Int? = null,
    val unitLabels: Map<String, String>? = null,
    /** The node holds the org's root key and makes a claim link for one of the [seats]. */
    val canInvite: Boolean = false,
)

fun interface OrgMembersSource { fun read(org: String): MembersRead }

sealed interface MembersRead {
    data class Ready(val people: OrgPeople) : MembersRead
    /** The node says it is not the viewer's to read (403), or the org is not theirs (404): the org is left out. */
    data object Denied : MembersRead
    data class Failed(val reason: Failure) : MembersRead
}
