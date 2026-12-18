package agency.android.inbox

import android.content.res.Configuration
import agency.android.client.node.Failure
import agency.android.client.organization.*
import agency.android.client.organization.outcomes.*
import agency.android.client.reading.Reading
import agency.android.client.organization.targets.*
import agency.android.organization.goal.*
import agency.android.organization.goal.numbers.EnterNumberForm
import agency.android.organization.goal.numbers.HistoryContent
import agency.android.organization.goal.numbers.rememberNumberControls
import agency.android.organization.outcomes.OutcomeFormat
import agency.android.organization.outcomes.OutcomeUi
import agency.android.organization.OrganizationWords
import agency.android.organization.state.UnitPageFrame
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import kotlin.coroutines.EmptyCoroutineContext
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import java.time.LocalDate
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

@Composable private fun ShowGoal(chart: OrganizationChart, unit: String, numbers: Reading<OutcomesRead, Nothing>? = null, entry: Boolean = false) {
    InboxTheme {
        UnitPageFrame(chart, unit, true, {}, selectedTab = "goal", tabs = listOf("state", "tasks", "budget", "goal")) {
            UnitGoalPanel(chart, unit, outcomes = numbers, numbers = if (entry) rememberNumberControls(NoNumbers, "acme", Dispatchers.Unconfined) {} else null)
        }
    }
}

/** A source that is never asked: a preview draws what the node has answered, and sends nothing. */
private object NoTargetChanges : UnitTargetChanges {
    override fun read(org: String, unit: String) = TargetChangesRead.Denied
    override fun set(org: String, unit: String, kpi: String, value: String, by: String) = TargetWrite.NotKnown
    override fun clear(org: String, unit: String, kpi: String) = TargetWrite.NotKnown
}

/** The owner's tab as the node answered it: every KPI of the definition, and the changes that wait for the root key. */
@Composable private fun ShowOwnerGoal(unit: String, held: List<HeldTargetChange> = emptyList(), sheet: SheetMode? = null) {
    val scope = rememberCoroutineScope()
    val controls = remember { TargetControls(TargetChangesRead.Ready(goalChart.kpis, held), null, TargetActions(NoTargetChanges, "acme", unit, scope, EmptyCoroutineContext) { _, _ -> }) }
    InboxTheme {
        UnitPageFrame(goalChart, unit, true, {}, selectedTab = "goal", tabs = listOf("state", "tasks", "budget", "goal")) {
            UnitGoalPanel(goalChart, unit, targets = controls, openedSheet = sheet)
        }
    }
}

/** An owner's node with no number entered: the previews draw the controls, not a read. */
private object NoNumbers : OutcomeNumbers {
    override fun history(org: String, kpi: String) = NumberHistoryRead.Ready(emptyList())
    override fun enter(org: String, input: NumberInput) = NumberWrite.NotKnown
}

private fun number(date: String, value: Double) = NumberOnDay(date, value, null)

// The owner's numbers of the two KPIs Product aims at: revenue with gaps between its days, activation falling; the third KPI has no number yet.
private val goalNumbers = Reading.Complete(OutcomesRead.Ready(Outcomes("acme", 90, "2026-08-27", "2026-11-24", "2026-11-24T12:00:00Z", listOf(
    KpiSeries(OutcomeKpi("revenue", "売上", KpiUnit.MONEY, "JPY", GoodWhen.HIGHER),
        listOf(number("2026-09-30", 1_090_000.0), number("2026-10-31", 1_200_000.0), number("2026-11-12", 1_240_000.0), number("2026-11-20", 1_350_000.0)),
        number("2026-08-31", 1_010_000.0)),
    KpiSeries(OutcomeKpi("activation", "利用開始率", KpiUnit.PERCENT, null, GoodWhen.HIGHER),
        listOf(number("2026-09-15", 47.0), number("2026-10-20", 45.0), number("2026-11-17", 43.2), number("2026-11-24", 41.5)), number("2026-08-30", 48.0)),
    KpiSeries(OutcomeKpi("response", "返信までの時間", KpiUnit.SECONDS, null, GoodWhen.LOWER), emptyList(), null)))))

@PreviewTest @PhonePreviews @Composable fun UnitGoalOwn() = ShowGoal(goalChart, "product")
@PreviewTest @PhonePreviews @Composable fun UnitGoalAbove() = ShowGoal(goalChart, "dev")
@PreviewTest @PhonePreviews @Composable fun UnitGoalNearestAbove() = ShowGoal(goalChart, "app")
@PreviewTest @PhonePreviews @Composable fun UnitGoalNone() = ShowGoal(goalChart, "lab")
@PreviewTest @PhonePreviews @Composable fun UnitGoalNumbers() = ShowGoal(goalChart, "product", goalNumbers)
@PreviewTest @PhonePreviews @Composable fun UnitGoalNumbersEntry() = ShowGoal(goalChart, "product", goalNumbers, entry = true)
@PreviewTest @PhonePreviews @Composable fun UnitGoalNumberForm() = NumberPreview {
    EnterNumberForm(rememberNumberControls(NoNumbers, "acme", Dispatchers.Unconfined) {}!!, goalRevenue, LocalDate.of(2026, 11, 24), it) {}
}
@PreviewTest @PhonePreviews @Composable fun UnitGoalNumberHistory() = NumberPreview {
    HistoryContent(NumberHistoryRead.Ready(listOf(
        NumberEntry("revenue", "2026-11-20", 1_350_000.0, "2026-11-20T10:00:00Z"), NumberEntry("revenue", "2026-11-20", 1_300_000.0, "2026-11-20T09:00:00Z"),
        NumberEntry("revenue", "2026-11-12", 1_240_000.0, "2026-11-12T09:00:00Z"))), goalRevenue, it) {}
}

private val goalRevenue = OutcomeKpi("revenue", "売上", KpiUnit.MONEY, "JPY", GoodWhen.HIGHER)

@Composable private fun NumberPreview(content: @Composable (OutcomeUi) -> Unit) = InboxTheme {
    val locale = LocalConfiguration.current.locales[0]
    val words = OrganizationWords.forLanguage(locale.language)
    Column(Modifier.padding(16.dp)) { content(OutcomeUi(words, OutcomeFormat(locale, words)) {}) }
}
@PreviewTest @PhonePreviews @Composable fun UnitGoalNumbersLoading() = ShowGoal(goalChart, "product", Reading.Loading)
@PreviewTest @PhonePreviews @Composable fun UnitGoalNumbersUnread() = ShowGoal(goalChart, "product", Reading.Complete(OutcomesRead.Failed(Failure.TRANSPORT)))

// The owner on Development: a target can be set for revenue and the time to answer, activation has its own; a change of the time to answer waits for the root key.
@PreviewTest @PhonePreviews @Composable fun UnitGoalOwner() = ShowOwnerGoal("dev", listOf(HeldTargetChange("h1", "response", false, "3600", "2027-03-31")))
@PreviewTest @PhonePreviews @Composable fun UnitGoalOwnerRemoving() = ShowOwnerGoal("dev", listOf(HeldTargetChange("h1", "activation", true)))
@PreviewTest @PhonePreviews @Composable fun UnitGoalSheetNew() = ShowOwnerGoal("dev", sheet = SheetMode.New(goalChart.kpis.filter { it.id != "activation" }))
@PreviewTest @PhonePreviews @Composable fun UnitGoalSheetOwn() = ShowOwnerGoal("dev", sheet = SheetMode.Own(goalChart.kpis.first { it.id == "activation" }, ChartTarget("activation", "45", "2027-01-31")))

@PreviewTest @Preview(name = "phone-en", widthDp = 390, heightDp = 844, locale = "en", uiMode = Configuration.UI_MODE_NIGHT_NO)
// The same targets as the Japanese ones, with the labels in English: the language changes how a figure is written, never its currency or amount.
@Composable fun UnitGoalEnglish() = ShowGoal(OrganizationChart("acme", "Acme", 1, 2, null, null, listOf(
    goalUnit("product", "Product", null, ChartTarget("revenue", "1200000", "2027-03-31"), ChartTarget("activation", "41.5", "2027-03-31")),
    goalUnit("dev", "Development", "product", ChartTarget("activation", "45", "2027-01-31"))), emptyList(), listOf(
    ChartKpi("revenue", "Revenue", KpiUnit.MONEY, "JPY"), ChartKpi("activation", "Activation", KpiUnit.PERCENT, null))), "dev")
