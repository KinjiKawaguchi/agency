package agency.android.client.organization.state

import agency.android.client.node.Failure

/** Reads stay on the admitted home node, including teams hosted elsewhere. */
interface UnitStates {
    fun agents(org: String, team: String): UnitRead<List<AgentState>>
    fun activity(org: String, team: String, since: String): UnitRead<ActivityPage>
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
        val ref: String, val title: String, val assignee: String?, val from: String?, val to: String?) : UnitEvent
}
