package agency.android.organization.outcomes

import agency.android.client.organization.KpiUnit
import agency.android.client.organization.outcomes.*

internal fun day(date: String, value: Double, note: String? = null) = NumberOnDay(date, value, note)

internal val revenue = OutcomeKpi("revenue", "Monthly revenue", KpiUnit.MONEY, "JPY", GoodWhen.HIGHER)
internal val activation = OutcomeKpi("activation", "Activation", KpiUnit.PERCENT, null, GoodWhen.HIGHER)
internal val leadTime = OutcomeKpi("lead-time", "Lead time of a feature", KpiUnit.SECONDS, null, GoodWhen.LOWER)
internal val balance = OutcomeKpi("balance", "Cash balance", KpiUnit.MONEY, "USD", null)

/** Revenue rose from its baseline, activation fell, the lead time has no number, and the balance went below zero. */
internal fun outcomes(vararg series: KpiSeries, until: String = "2026-11-24", days: Int = 14) =
    Outcomes("acme", days, "2026-11-11", until, "2026-11-24T12:00:00Z", series.toList())

internal val sampleSeries = arrayOf(
    KpiSeries(revenue, listOf(day("2026-11-20", 1_350_000.0, "Before the month's last invoices")), day("2026-10-31", 1_200_000.0)),
    KpiSeries(activation, listOf(day("2026-11-17", 43.2), day("2026-11-24", 41.5)), day("2026-11-10", 45.0)),
    KpiSeries(leadTime, emptyList(), null),
    KpiSeries(balance, listOf(day("2026-11-18", 1200.0), day("2026-11-21", -300.5)), null))
