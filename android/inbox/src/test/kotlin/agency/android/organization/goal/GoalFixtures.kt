package agency.android.organization.goal

import agency.android.client.organization.*

internal fun unit(id: String, label: String, parent: String?, vararg targets: ChartTarget) =
    ChartUnit(id, label, parent, null, null, ChartHolds(0, 0), null, null, targets.toList())

internal val revenue = ChartKpi("revenue", "Revenue", KpiUnit.MONEY, "JPY")
internal val activation = ChartKpi("activation", "Activation", KpiUnit.PERCENT, null)
internal val response = ChartKpi("response", "Time to answer", KpiUnit.SECONDS, null)

/**
 * Product aims at revenue and activation; Dev, below it, has its own activation target and none for revenue; App, below Dev, has none of its
 * own; Studio, below Product, has a revenue target only.
 */
internal fun goalChart() = OrganizationChart("acme", "Acme", 1, 2, null, null, listOf(
    unit("product", "Product", null, ChartTarget("revenue", "1200000", "2027-03-31"), ChartTarget("activation", "41.5", "2027-03-31")),
    unit("dev", "Dev", "product", ChartTarget("activation", "45", "2027-01-31")),
    unit("app", "App", "dev"),
    unit("studio", "Studio", "product", ChartTarget("revenue", "300000", "2026-12-31")),
    unit("lab", "Lab", null)), emptyList(), listOf(revenue, activation, response))
