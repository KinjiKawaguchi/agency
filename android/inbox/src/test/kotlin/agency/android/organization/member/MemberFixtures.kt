package agency.android.organization.member

import agency.android.client.organization.ChartMember
import agency.android.client.organization.ChartMemberKind
import agency.android.client.organization.OrganizationChart
import agency.android.organization.chart
import agency.android.organization.unit

/** alice (the viewer) is in App and heads Product; builder is an agent in App. Demo names only. */
internal fun memberChart(): OrganizationChart = chart().copy(
    viewer = "alice",
    units = listOf(unit("Product").copy(head = "alice"), unit("App", "Product")),
    members = listOf(
        ChartMember("alice", "Alice", ChartMemberKind.PERSON, "member", "App", null, listOf("Product"), "App"),
        ChartMember("builder", "Builder", ChartMemberKind.AGENT, null, "App", "alice", emptyList(), "App"),
        ChartMember("bob", "Bob", ChartMemberKind.PERSON, "member", "App", "alice", emptyList(), "App"),
    ),
)
