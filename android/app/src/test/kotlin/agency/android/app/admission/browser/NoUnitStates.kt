package agency.android.app.admission.browser

import agency.android.client.organization.state.*

/** The states of a unit page that a test of another read does not ask. */
internal object NoUnitStates : UnitStates {
    override fun waiting(org: String, team: String) = agency.android.client.organization.state.UnitRead.Denied
    override fun people(org: String, team: String, viewer: String?) = agency.android.client.organization.state.UnitRead.Denied
    override fun agents(org: String, team: String): UnitRead<List<AgentState>> = UnitRead.Unavailable
    override fun activity(org: String, team: String, since: String): UnitRead<ActivityPage> = UnitRead.Unavailable
}
