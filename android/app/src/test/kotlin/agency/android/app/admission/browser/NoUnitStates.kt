package agency.android.app.admission.browser

import agency.android.client.organization.state.*

/** The states of a unit page that a test of another read does not ask. */
internal object NoUnitStates : UnitStates {
    override fun view(org: String, team: String): UnitRead<TeamView> = UnitRead.Unavailable
    override fun activity(org: String, team: String, since: String): UnitRead<ActivityPage> = UnitRead.Unavailable
}
