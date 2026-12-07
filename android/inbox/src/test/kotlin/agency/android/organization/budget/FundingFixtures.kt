package agency.android.organization.budget

import agency.android.client.organization.*
import agency.android.client.organization.budget.*
import java.time.Instant

internal val FUNDING_NOW: Instant = Instant.parse("2026-11-24T12:00:00Z")

private fun unit(id: String, label: String, parent: String?, node: String?) =
    ChartUnit(id, label, parent, null, node?.let { ChartTeam(it) }, ChartHolds(0, 0), null, null)

/** Product runs on the home node; App, Web, Studio and Labs run on four other nodes. Frank's node runs no team of this org. */
internal fun fundingChart() = OrganizationChart("acme", "Acme", 1, 2, null, null, listOf(
    unit("product", "Product", null, "https://home.example"), unit("dev", "Dev", "product", null),
    unit("app", "App", "dev", "https://bob.example/"), unit("web", "Web", "dev", "https://carol.example"),
    unit("studio", "Studio", "product", "https://dave.example"), unit("labs", "Labs", "product", "https://ERIN.example:443")), emptyList())

private fun weekly(utilization: Int, resetsAt: String, forecast: WindowForecast? = null) =
    UsageWindow(WindowName.SEVEN_DAY, utilization, resetsAt, forecast)

/** Max on the home node, at 62% with a pace that reaches the 80% line before its reset, reports the same account as Team Max on Bob's node. */
internal fun sampleFunding() = BudgetFunding(listOf(
    NodeFunding("https://home.example", "home", true, NodeFundingState.Read(listOf(
        FundingSource("max", "Max", FundingKind.SUBSCRIPTION, listOf(
            weekly(62, "2026-11-27T14:20:00Z", WindowForecast(91, ForecastStatus.ON_PACE, null, true)),
            UsageWindow(WindowName.FIVE_HOUR, 30, "2026-11-24T14:00:00Z", null)),
            "2026-11-24T11:55:00Z", listOf(SameSource("https://bob.example", "team-max"))),
        FundingSource("key", "API key", FundingKind.API_KEY, emptyList(), null, emptyList())))),
    NodeFunding("https://bob.example", "bob", false, NodeFundingState.Read(listOf(
        FundingSource("team-max", "Team Max", FundingKind.SUBSCRIPTION, listOf(weekly(40, "2026-11-28T00:00:00Z")),
            null, listOf(SameSource("https://home.example", "max")))))),
    NodeFunding("https://carol.example", "carol", false, NodeFundingState.Unreachable),
    NodeFunding("https://dave.example", "dave", false, NodeFundingState.NotShown),
    NodeFunding("https://erin.example", "erin", false, NodeFundingState.NotOffered("0.6.0")),
    NodeFunding("https://frank.example", "frank", false, NodeFundingState.Read(emptyList()))),
    listOf(FundingThreshold("max", 80), FundingThreshold("team-max", 50)))
