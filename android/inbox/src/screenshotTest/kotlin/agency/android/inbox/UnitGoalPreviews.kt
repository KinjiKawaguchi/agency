package agency.android.inbox

import android.content.res.Configuration
import agency.android.client.organization.*
import agency.android.organization.goal.UnitGoalPanel
import agency.android.organization.state.UnitPageFrame
import androidx.compose.runtime.Composable
import androidx.compose.ui.tooling.preview.Preview
import com.android.tools.screenshot.PreviewTest

private fun goalUnit(id: String, label: String, parent: String?, vararg targets: ChartTarget) =
    ChartUnit(id, label, parent, null, null, ChartHolds(0, 0), null, null, targets.toList())

// Product aims at revenue and activation; Development has its own activation target and none for revenue; App has none of its own; Lab has none at all.
private val goalChart = OrganizationChart("acme", "Acme", 1, 2, null, null, listOf(
    goalUnit("product", "プロダクト", null, ChartTarget("revenue", "1200000", "2027-03-31"), ChartTarget("activation", "41.5", "2027-03-31")),
    goalUnit("dev", "開発", "product", ChartTarget("activation", "45", "2027-01-31")),
    goalUnit("app", "アプリ", "dev"),
    goalUnit("lab", "研究室", null)), emptyList(), listOf(
    ChartKpi("revenue", "売上", KpiUnit.MONEY, "JPY"), ChartKpi("activation", "利用開始率", KpiUnit.PERCENT, null),
    ChartKpi("response", "返信までの時間", KpiUnit.SECONDS, null)))

@Composable private fun ShowGoal(chart: OrganizationChart, unit: String) {
    InboxTheme {
        UnitPageFrame(chart, unit, true, {}, selectedTab = "goal", tabs = listOf("state", "tasks", "budget", "goal")) { UnitGoalPanel(chart, unit) }
    }
}

@PreviewTest @PhonePreviews @Composable fun UnitGoalOwn() = ShowGoal(goalChart, "product")
@PreviewTest @PhonePreviews @Composable fun UnitGoalAbove() = ShowGoal(goalChart, "dev")
@PreviewTest @PhonePreviews @Composable fun UnitGoalNearestAbove() = ShowGoal(goalChart, "app")
@PreviewTest @PhonePreviews @Composable fun UnitGoalNone() = ShowGoal(goalChart, "lab")

@PreviewTest @Preview(name = "phone-en", widthDp = 390, heightDp = 844, locale = "en", uiMode = Configuration.UI_MODE_NIGHT_NO)
// The same targets as the Japanese ones, with the labels in English: the language changes how a figure is written, never its currency or amount.
@Composable fun UnitGoalEnglish() = ShowGoal(OrganizationChart("acme", "Acme", 1, 2, null, null, listOf(
    goalUnit("product", "Product", null, ChartTarget("revenue", "1200000", "2027-03-31"), ChartTarget("activation", "41.5", "2027-03-31")),
    goalUnit("dev", "Development", "product", ChartTarget("activation", "45", "2027-01-31"))), emptyList(), listOf(
    ChartKpi("revenue", "Revenue", KpiUnit.MONEY, "JPY"), ChartKpi("activation", "Activation", KpiUnit.PERCENT, null))), "dev")
