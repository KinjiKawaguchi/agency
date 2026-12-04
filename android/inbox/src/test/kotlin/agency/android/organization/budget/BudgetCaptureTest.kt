package agency.android.organization.budget

import agency.android.client.node.Failure
import agency.android.client.organization.*
import agency.android.client.organization.budget.*
import agency.android.inbox.InboxTheme
import agency.android.organization.*
import agency.android.organization.state.UnitPageFrame
import android.graphics.Bitmap
import android.graphics.Canvas
import android.view.View
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.test.*
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.unit.dp
import java.io.File
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "ja-w390dp-h844dp")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class BudgetCaptureTest {
    @get:Rule val compose = createComposeRule()
    @Test fun phoneLight() = capture("ja", "phone-light", false, false)
    @Test @Config(qualifiers = "ja-w390dp-h844dp-night") fun phoneDark() = capture("ja", "phone-dark", true, false)
    @Test @Config(qualifiers = "ja-w1440dp-h900dp") fun wideLight() = capture("ja", "wide-light", false, true)
    @Test @Config(qualifiers = "ja-w1440dp-h900dp-night") fun wideDark() = capture("ja", "wide-dark", true, true)
    @Test @Config(qualifiers = "en-w390dp-h844dp") fun englishPhone() = capture("en", "phone-en", false, false)

    private fun capture(language: String, suffix: String, dark: Boolean, wide: Boolean) {
        var state by mutableStateOf("ready")
        lateinit var view: View
        val chart = chart().copy(units = chart().units.filter { it.id != "outside" }.map {
            it.copy(label = if (language == "ja") when (it.id) { "root" -> "ものづくり"; "app" -> "アプリ"; else -> "調査" } else when (it.id) { "root" -> "Product"; "app" -> "App"; else -> "Research" })
        })
        compose.setContent {
            view = LocalView.current
            InboxTheme(dark) {
                Row(Modifier.fillMaxSize()) {
                    if (wide) OrganizationTreeScreen(OrganizationTreeRead.Ready(listOf(OrganizationBranch(
                        OrganizationRef("acme", "Acme"), OrganizationBranchRead.Answer(ChartRead.Ready(chart))))), {}, null, Modifier.width(360.dp))
                    key(state) { UnitPageFrame(chart, "root", !wide, {}, selectedTab = "budget", tasksVisible = true, budgetVisible = true) {
                        UnitBudgetPanel(chart, "root", answer(state, chart), {}, {})
                    } }
                }
            }
        }
        for (case in listOf("ready", "unset", "uncapped", "over", "partial", "mixed", "loading", "failed")) {
            compose.runOnIdle { state = case }; compose.waitForIdle()
            compose.onNodeWithTag("unit-page").performSemanticsAction(SemanticsActions.ScrollBy) { it(0f, -10000f) }
            compose.waitForIdle()
            save(view, "$case-$suffix")
            if (case == "ready") {
                compose.onNodeWithText(if (language == "ja") "契約" else "Subscriptions", substring = false).performScrollTo()
                compose.onNodeWithText(if (language == "ja") "枠が戻ります" else "The allowance resets", substring = true).performScrollTo()
                compose.waitForIdle(); save(view, "subscriptions-$suffix")
            }
        }
    }
    private fun save(view: View, name: String) {
        val directory = File(System.getProperty("agency.captures"), "unit-budget").apply { mkdirs() }
        compose.runOnIdle {
            val bitmap = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)
            view.draw(Canvas(bitmap))
            File(directory, "$name.png").outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
            bitmap.recycle()
        }
    }
    private fun answer(case: String, chart: OrganizationChart): BudgetSnapshot {
        if (case == "loading") return BudgetSnapshot()
        if (case == "failed") return BudgetSnapshot(loaded(BudgetRead.Failed(Failure.TRANSPORT)), loaded(BudgetRead.Failed(Failure.TRANSPORT)), loaded(BudgetRead.Failed(Failure.TRANSPORT)))
        val cap = when (case) { "unset", "uncapped" -> null; "over" -> 40L; else -> 100L }
        val given = if (case == "unset") null else 60L
        val rows = listOf(UnitBudget("root", BudgetAmount(42.0, cap, cap?.let { if (case == "over") "over" else "ok" }, case == "partial"), given, case == "over"),
            UnitBudget("app", amount(if (case == "unset") null else 20), null, false),
            UnitBudget("site", amount(if (case == "unset") null else 40), null, false))
        val teams = chart.units.map { row ->
            TeamSpend(row, if (case == "partial" && row.id == "site") BudgetRead.Failed(Failure.TRANSPORT) else
                BudgetRead.Ready(TeamBudget(if (case == "mixed" && row.id == "site") "2026-11-30" else "2026-11-23", amount(spent = 14.0))))
        }
        return BudgetSnapshot(loaded(BudgetRead.Ready(budgets().copy(units = rows))), loaded(BudgetRead.Ready(teams)), loaded(BudgetRead.Ready(funding())))
    }
}
