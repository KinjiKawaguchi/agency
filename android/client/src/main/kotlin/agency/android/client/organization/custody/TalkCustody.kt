package agency.android.client.organization.custody

import agency.android.client.node.Failure
import agency.android.client.organization.changes.OrgChangeWrite

/**
 * The owner's say in who may write to a team's agents (`docs/protocol.md`, "Who may write, from the owner's client"): asked of the node that holds the org's root key, which signs it at once or
 * holds it for the root key. Only the owner's session toward a node that lists `talkCustodyChanges` has one; the app never signs the change.
 */
interface TeamTalkCustody {
    /** Whether this account is offered the change on [org]: it holds the org's root key here. Answered without the network. */
    fun isOffered(org: String): Boolean

    /** The newest change of this team that waits for the root key, if any. */
    fun read(org: String, team: String): TalkCustodyRead

    /** Asks for the hardware only, or for browsers too. */
    fun set(org: String, team: String, letsBrowsers: Boolean): OrgChangeWrite
}

/** A change that waits for the root key: [letsBrowsers] is what it does once signed, or unknown where the node wrote it in a form this client does not read. */
data class HeldTalkCustody(val id: String, val letsBrowsers: Boolean?)

/** [Denied] is the node's or the app's no (not the owner of this org's root): nothing is offered, and nothing is said. */
sealed interface TalkCustodyRead {
    data class Ready(val held: HeldTalkCustody?) : TalkCustodyRead
    data object Denied : TalkCustodyRead
    data class Failed(val reason: Failure) : TalkCustodyRead
}

/** Whether a list of custodies lets browsers write. */
fun letsBrowsersWrite(custody: List<String>?): Boolean = custody?.contains("browser") == true
