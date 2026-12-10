package agency.android.organization

import agency.android.client.organization.state.AgentState
import agency.android.client.organization.state.TeamView
import agency.android.client.organization.state.UnitRead

/** One read of a team's view as a fake gives it: each part is what the test names, and a part it does not name is refused. */
internal fun teamViewOf(
    agents: () -> UnitRead<List<AgentState>> = { UnitRead.Denied },
    waiting: () -> UnitRead<Int> = { UnitRead.Denied },
    people: (String?) -> UnitRead<List<AgentState>> = { UnitRead.Denied },
): UnitRead<TeamView> = UnitRead.Ready(TeamView(agents, waiting, people))
