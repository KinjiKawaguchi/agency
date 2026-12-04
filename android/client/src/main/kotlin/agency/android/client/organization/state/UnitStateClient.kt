package agency.android.client.organization.state

import agency.android.client.inbox.Me
import agency.android.client.node.*

internal class UnitStateClient(capabilities: Set<String>, viewer: Me,
    get: (String) -> NodeResponse) : UnitStates {
    override fun agents(org: String, team: String): UnitRead<List<AgentState>> = UnitRead.Failed(Failure.INVALID_RESPONSE)
    override fun activity(org: String, team: String, since: String): UnitRead<ActivityPage> = UnitRead.Failed(Failure.INVALID_RESPONSE)
}
