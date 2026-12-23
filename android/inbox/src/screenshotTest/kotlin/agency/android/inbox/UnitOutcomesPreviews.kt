package agency.android.inbox

import android.content.res.Configuration
import agency.android.client.node.Failure
import agency.android.client.organization.*
import agency.android.client.organization.outcomes.*
import agency.android.client.reading.Reading
import agency.android.organization.outcomes.UnitOutcomesPanel
import agency.android.organization.state.UnitPageFrame
import androidx.compose.runtime.Composable
import androidx.compose.ui.tooling.preview.Preview
import com.android.tools.screenshot.PreviewTest

private fun unit(id: String, label: String) = ChartUnit(id, label, null, null, null, ChartHolds(0, 0), null, null, emptyList())
private val outcomesChart = OrganizationChart("acme", "Acme", 1, 2, null, null, listOf(unit("product", "プロダクト")), emptyList(), emptyList())
private val tabs = listOf("state", "tasks", "budget", "goal", "results")

private fun day(date: String, value: Double) = NumberOnDay(date, value, null)

// Revenue has runs of days with gaps between them and rose past its baseline, activation fell, the lead time has no number yet, and the cash balance went below zero (so it is listed).
private val demoSeries = listOf(
    KpiSeries(OutcomeKpi("revenue", "月次売上", KpiUnit.MONEY, "JPY", GoodWhen.HIGHER),
        // A run of three days, a gap, a run of two, a gap, and one day: the line, its breaks and a lone mark.
        listOf(day("2026-11-12", 1_240_000.0), day("2026-11-13", 1_255_000.0), day("2026-11-14", 1_270_000.0), day("2026-11-18", 1_310_000.0),
            day("2026-11-19", 1_330_000.0), day("2026-11-23", 1_410_000.0)),
        day("2026-10-31", 1_200_000.0)),
    KpiSeries(OutcomeKpi("activation", "利用開始率", KpiUnit.PERCENT, null, GoodWhen.HIGHER),
        listOf(day("2026-11-11", 45.0), day("2026-11-14", 44.1), day("2026-11-17", 43.2), day("2026-11-24", 41.5)), day("2026-11-10", 45.0)),
    KpiSeries(OutcomeKpi("lead-time", "機能の所要時間", KpiUnit.SECONDS, null, GoodWhen.LOWER), emptyList(), null),
    KpiSeries(OutcomeKpi("balance", "現金残高", KpiUnit.MONEY, "JPY", null), listOf(day("2026-11-18", 120_000.0), day("2026-11-21", -30_500.0)), null))

private fun outcomesOf(series: List<KpiSeries>) = Reading.Complete(OutcomesRead.Ready(
    Outcomes("acme", 14, "2026-11-11", "2026-11-24", "2026-11-24T12:00:00Z", series)))

private val demoTargets = mapOf("revenue" to "2000000", "activation" to "45", "lead-time" to "60", "balance" to "500000")

// The unit of the preview has a target for each of the demo KPIs, or for none.
private fun aimingAt(kpis: List<String>) = outcomesChart.copy(
    kpis = demoSeries.map { ChartKpi(it.kpi.id, it.kpi.label, it.kpi.unit, it.kpi.currency) },
    units = outcomesChart.units.map { unit -> unit.copy(targets = kpis.map { ChartTarget(it, demoTargets.getValue(it), "2027-03-31") }) })

@Composable private fun ShowOutcomes(reading: Reading<OutcomesRead, Nothing>, targeted: List<String> = demoSeries.map { it.kpi.id }) {
    InboxTheme {
        val chart = aimingAt(targeted)
        UnitPageFrame(chart, "product", true, {}, selectedTab = "results", tabs = tabs) { UnitOutcomesPanel(chart, "product", reading) {} }
    }
}

@PreviewTest @PhonePreviews @Composable fun UnitOutcomesKpis() = ShowOutcomes(outcomesOf(demoSeries.take(2)))
@PreviewTest @PhonePreviews @Composable fun UnitOutcomesListedAndEmpty() = ShowOutcomes(outcomesOf(demoSeries.drop(2)))
@PreviewTest @PhonePreviews @Composable fun UnitOutcomesNone() = ShowOutcomes(outcomesOf(emptyList()))
@PreviewTest @PhonePreviews @Composable fun UnitOutcomesLoading() = ShowOutcomes(Reading.Loading)
@PreviewTest @PhonePreviews @Composable fun UnitOutcomesNoTarget() = ShowOutcomes(outcomesOf(demoSeries), targeted = emptyList())
@PreviewTest @PhonePreviews @Composable fun UnitOutcomesFailed() = ShowOutcomes(Reading.Complete(OutcomesRead.Failed(Failure.REJECTED)))

@PreviewTest @Preview(name = "phone-en", widthDp = 390, heightDp = 844, locale = "en", uiMode = Configuration.UI_MODE_NIGHT_NO)
// The same numbers as the Japanese ones, with the names in English: the language changes how a figure is written, never its currency or amount.
@Composable fun UnitOutcomesEnglish() = ShowOutcomes(outcomesOf(listOf(
    KpiSeries(OutcomeKpi("revenue", "Monthly revenue", KpiUnit.MONEY, "JPY", GoodWhen.HIGHER), demoSeries[0].points, demoSeries[0].before),
    KpiSeries(OutcomeKpi("activation", "Activation", KpiUnit.PERCENT, null, GoodWhen.HIGHER), demoSeries[1].points, demoSeries[1].before))))
