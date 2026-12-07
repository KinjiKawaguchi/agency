package agency.android.organization.state

import agency.android.client.reading.Failure
import agency.android.client.reading.Reading
import agency.android.client.talk.ConversationKey
import agency.android.client.talk.TalkableAgent
import androidx.compose.runtime.*
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.withContext
import kotlin.coroutines.CoroutineContext

/**
 * Talking from the organization screens, when the host offers it: [agents] reads the agents the node lists for talking
 * (blocking, run where the route runs its reads), and [open] opens the talk entry on one's conversation.
 */
class OrganizationTalk(val agents: () -> List<TalkableAgent>, val open: (ConversationKey) -> Unit)

/** The agents the node lists for talking: an agent of the chart has a talk link only once this is whole. */
internal typealias TalkTargetsRead = Reading<List<TalkableAgent>, Nothing>

/** The talk links a unit page draws: the node's list, and how to open a conversation. */
internal class UnitTalkLinks(val targets: TalkTargetsRead, val open: (ConversationKey) -> Unit)

/** The conversation with an org's agent, when the node lists one for it (the web's `orgAgentEntry`). */
internal fun TalkTargetsRead.orgAgentEntry(org: String, member: String): TalkableAgent? =
    (this as? Reading.Complete)?.value?.firstOrNull { it.org == org && it.orgAgent == member }

/** Reads the talk targets once per [talk]; null when the host offers no talking. */
@Composable
internal fun rememberUnitTalkLinks(talk: OrganizationTalk?, reads: CoroutineContext): UnitTalkLinks? {
    if (talk == null) return null
    val targets by produceState<TalkTargetsRead>(Reading.Loading, talk) {
        // A new talk is a new session: no link of the one before it stays while its list is read.
        value = Reading.Loading
        value = try {
            Reading.Complete(withContext(reads) { talk.agents() })
        } catch (cancelled: CancellationException) { throw cancelled }
        // Without the list no link is drawn; its words are not kept, and the unit page has no failure of its own to show.
        catch (_: Exception) { Reading.Unreadable(listOf(Failure("the agents to talk to could not be read"))) }
    }
    return UnitTalkLinks(targets, talk.open)
}
