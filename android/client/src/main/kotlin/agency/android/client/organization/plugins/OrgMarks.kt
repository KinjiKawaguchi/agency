package agency.android.client.organization.plugins

import agency.android.client.node.Failure

/** The units of an org the node says the tree marks (`GET /api/orgs/{org}/plugins`), the owner's alone. */
fun interface OrgMarks { fun read(org: String): MarksRead }
sealed interface MarksRead {
    /** `units` are the ones the node says `marked` for, in the org `org`; no count of broken rules marks a unit. */
    data class Ready(val org: String, val units: Set<String>) : MarksRead
    data object Denied : MarksRead
    data class Failed(val reason: Failure) : MarksRead
}
