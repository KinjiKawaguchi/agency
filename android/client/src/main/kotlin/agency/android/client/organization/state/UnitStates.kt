package agency.android.client.organization.state

import agency.android.client.node.Failure

/** Reads stay on the admitted home node, including teams hosted elsewhere. */
interface UnitStates {
    /**
     * One read of a team's view, which every page takes what it needs from (the agents, the people, the requests that wait for the viewer), as the web's pages take theirs from one
     * answer. The reads of a team made within a short time are one request to the node. A page asks for a part of it with [agents], [people] and [waiting], so that a new use of the
     * view is a new part of [TeamView] and no new read.
     */
    fun view(org: String, team: String): UnitRead<TeamView>
    fun activity(org: String, team: String, since: String): UnitRead<ActivityPage>
}

/**
 * What one read of a team's view says, part by part: each part is judged on its own, so an answer that is wrong in one part (its requests, say) does not take away another (its
 * agents), as it did when each part was a read of its own. A part is worked out from the answer already read, never from the node.
 */
class TeamView(
    private val agentsRead: () -> UnitRead<List<AgentState>>,
    private val waitingRead: () -> UnitRead<Int>,
    private val peopleRead: (viewer: String?) -> UnitRead<List<AgentState>>,
) {
    /** The org agents the team names, by the node's join through `agentParties`, never by label. */
    fun agents(): UnitRead<List<AgentState>> = agentsRead()

    /**
     * How many requests of the team wait for the viewer's answer: the ones the node lists as the viewer's to decide (`mine`) whose turn is the viewer's, the rule the inbox lists them by.
     */
    fun waiting(): UnitRead<Int> = waitingRead()

    /**
     * The state the view gives the people of the org it names: [AgentState.id] is the org person's id and [AgentState.name] the team's name for them. `viewer` is the viewer's own org
     * person id, for the one participant the team addresses as the viewer.
     */
    fun people(viewer: String?): UnitRead<List<AgentState>> = peopleRead(viewer)
}

/** The agents a team's view names, from the one read of it. */
fun UnitStates.agents(org: String, team: String): UnitRead<List<AgentState>> = view(org, team).part { it.agents() }

/** The people of the org a team's view names, from the one read of it. */
fun UnitStates.people(org: String, team: String, viewer: String?): UnitRead<List<AgentState>> = view(org, team).part { it.people(viewer) }

/** How many requests of the team wait for the viewer's answer, from the one read of the view. */
fun UnitStates.waiting(org: String, team: String): UnitRead<Int> = view(org, team).part { it.waiting() }

private fun <T> UnitRead<TeamView>.part(of: (TeamView) -> UnitRead<T>): UnitRead<T> = when (this) {
    is UnitRead.Ready -> of(value)
    UnitRead.Denied -> UnitRead.Denied
    UnitRead.Unavailable -> UnitRead.Unavailable
    is UnitRead.Failed -> this
}

sealed interface UnitRead<out T> {
    data class Ready<T>(val value: T) : UnitRead<T>
    data object Denied : UnitRead<Nothing>
    data object Unavailable : UnitRead<Nothing>
    data class Failed(val reason: Failure) : UnitRead<Nothing>
}

/** The org agent id is joined only through the node's agentParties, never its label. */
data class AgentState(val id: String, val name: String, val state: String, val since: String?, val note: String)
data class ActivityPage(val generatedAt: String, val events: List<UnitEvent>, val truncated: Boolean, val through: String)
sealed interface UnitEvent {
    val id: String
    val at: String
    data class Message(override val id: String, override val at: String,
        val from: String, val to: String, val summary: String) : UnitEvent
    data class Item(override val id: String, override val at: String, val kind: String,
        val ref: String, val title: String, val assignee: String?, val from: String?, val to: String?,
        /** Who opened or merged a pull request, by the runtime's name for them; null for the other kinds, and for a pull request whose author the runtime does not give. */
        val by: String? = null) : UnitEvent
}
