package agency.android.organization.member

import agency.android.client.organization.ChartMember
import agency.android.client.organization.ChartMemberKind
import agency.android.client.organization.ChartUnit
import agency.android.client.organization.OrganizationChart

/** What the page of a member says they may do, in the order it draws them. Nothing here is a setting. */
internal enum class Permission(val key: String) {
    DECIDES("decides"), SIGNS("signs"), READS("reads"), ORG_CHANGES("orgChanges"),
}

/**
 * An agent decides nothing, signs nothing (it holds no key) and reads its own team. A person decides the requests addressed to them; their
 * role and what they read are not drawn, since the node's word for the role is not what a person's page promises, and the org changes of the
 * root key are the viewer's own, on the node that holds it. A node that does not say whether it holds the root key (`isRootNode == null`) is
 * not taken to hold it.
 */
internal fun permissionsOf(kind: ChartMemberKind, isViewer: Boolean, isRootNode: Boolean?): List<Permission> = when {
    kind == ChartMemberKind.AGENT -> listOf(Permission.DECIDES, Permission.SIGNS, Permission.READS)
    isViewer && isRootNode == true -> listOf(Permission.DECIDES, Permission.ORG_CHANGES)
    else -> listOf(Permission.DECIDES)
}

/** The word of a permission's value: an agent decides nothing, a person the requests addressed to them. */
internal fun permissionValueKey(permission: Permission, kind: ChartMemberKind): String = when (permission) {
    Permission.DECIDES -> if (kind == ChartMemberKind.AGENT) "none" else "addressedToThem"
    Permission.SIGNS -> "holdsNoKey"
    Permission.READS -> "ownTeam"
    Permission.ORG_CHANGES -> "rootKeyHere"
}

/** A unit a member is in (their own) or heads, with what they are there: the main one or also, and the head. */
internal data class Place(val unit: ChartUnit, val isMain: Boolean, val isHead: Boolean)

/** The units of the member, in the chart's order. */
internal fun placesOf(chart: OrganizationChart, member: ChartMember): List<Place> =
    chart.units.filter { it.id == member.unit || it.id in member.heads }
        .map { Place(it, isMain = it.id == member.unit, isHead = it.head == member.id) }
