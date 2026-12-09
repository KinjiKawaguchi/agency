package agency.android.inbox

import agency.android.client.organization.*
import agency.android.client.organization.plugins.*
import agency.android.client.reading.Reading
import agency.android.organization.OrganizationBranch
import agency.android.organization.OrganizationTreeScreen
import agency.android.organization.goal.UnitGoalPanel
import agency.android.organization.state.UnitPageFrame
import androidx.compose.runtime.Composable
import com.android.tools.screenshot.PreviewTest

private fun ruleUnit(id: String, label: String, parent: String?, vararg targets: ChartTarget) =
    ChartUnit(id, label, parent, null, null, ChartHolds(0, 0), null, null, targets.toList())

// Demo names only: プロダクト has a target for 利用開始率, 開発 under it has none; a maintenance plugin is attached to 開発 and a numbers plugin to プロダクト.
private val rulesChart = OrganizationChart("acme", "Acme", 1, 2, null, null, listOf(
    ruleUnit("product", "プロダクト", null, ChartTarget("activation", "41.5", "2027-03-31")), ruleUnit("dev", "開発", "product")), emptyList(),
    listOf(ChartKpi("activation", "利用開始率", KpiUnit.PERCENT, null)))

private fun rules(vararg rules: PanelRule) = rules.toList()

private val maintenance = PluginPanel("maintenance", "保守の状態", "リポジトリの警告と更新", "dev", 3600, PanelState.OK, emptyList(), rules(
    PanelRule("alerts", "脆弱性の警告が 0 件", RuleState.BROKEN, RuleUnit.COUNT, "3", "0", Beyond(3, listOf("node", "docs"))),
    PanelRule("fresh", "7 日以内に更新", RuleState.KEPT, RuleUnit.SECONDS, "172800", "604800"),
    PanelRule("review", "レビューの待ち時間", RuleState.OFF, RuleUnit.SECONDS, "5400"),
    PanelRule("coverage", "試験の網羅率", RuleState.UNKNOWN, RuleUnit.PERCENT)))

private val numbers = PluginPanel("numbers", "開発の数字", "マージ、出荷までの時間、費用", "product", 86_400, PanelState.OK, emptyList(), rules(
    PanelRule("merge", "マージの数", RuleState.KEPT, RuleUnit.COUNT, "18", "10")))

@Composable private fun ShowRules(unit: String, vararg panels: PluginPanel) = InboxTheme {
    UnitPageFrame(rulesChart, unit, true, {}, selectedTab = "goal", tabs = listOf("state", "tasks", "budget", "goal")) {
        UnitGoalPanel(rulesChart, unit, Reading.Complete(PluginsRead.Ready(UnitPanels("acme", unit, panels.toList()))))
    }
}

@PreviewTest @PhonePreviews @Composable fun RulesOnAUnitWithNoTarget() = ShowRules("dev", maintenance, numbers)
@PreviewTest @PhonePreviews @Composable fun RulesOnAUnitWithATarget() = ShowRules("product", numbers)

@PreviewTest @PhonePreviews @Composable fun TreeWithAMarkedUnit() = InboxTheme {
    OrganizationTreeScreen(Reading.Complete(listOf(OrganizationBranch(OrganizationRef("acme", "Acme"), Reading.Complete(ChartRead.Ready(rulesChart)))))), {}, null,
        marks = mapOf("acme" to setOf("dev")))
}
