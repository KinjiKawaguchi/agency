package agency.android.organization.budget

import agency.android.client.node.Failure
import agency.android.client.organization.*
import agency.android.client.organization.budget.*
import agency.android.client.reading.Reading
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
class UnitBudgetCaptureTest {
    @get:Rule val compose = createComposeRule()
    @Test fun phoneLight() = capture("ja", "phone-light", false, false)
    @Test @Config(qualifiers = "ja-w390dp-h844dp-night") fun phoneDark() = capture("ja", "phone-dark", true, false)
    @Test @Config(qualifiers = "ja-w1440dp-h900dp") fun wideLight() = capture("ja", "wide-light", false, true)
    @Test @Config(qualifiers = "ja-w1440dp-h900dp-night") fun wideDark() = capture("ja", "wide-dark", true, true)
    @Test @Config(qualifiers = "en-w390dp-h844dp") fun englishPhone() = capture("en", "phone-en", false, false)
    @Test @Config(qualifiers = "en-w390dp-h844dp-night") fun englishPhoneDark() = capture("en", "phone-en-dark", true, false)

    private fun capture(language: String, suffix: String, dark: Boolean, wide: Boolean) {
        var case by mutableStateOf("unit")
        lateinit var view: View
        val ja = language == "ja"
        val names = mapOf("product" to if (ja) "ものづくり" else "Product", "dev" to if (ja) "開発" else "Development",
            "app" to if (ja) "アプリ" else "App", "web" to if (ja) "ウェブ" else "Web", "studio" to if (ja) "スタジオ" else "Studio")
        val chart = budgetChart().let { it.copy(units = it.units.map { unit -> unit.copy(label = names.getValue(unit.id)) }) }
        val unit = { if (case == "over") "dev" else "product" }
        compose.setContent {
            view = LocalView.current
            InboxTheme(dark) {
                Row(Modifier.fillMaxSize()) {
                    if (wide) OrganizationTreeScreen(Reading.Complete(listOf(OrganizationBranch(
                        OrganizationRef("acme", "Acme"), Reading.Complete(ChartRead.Ready(chart))))), {}, null, Modifier.width(360.dp))
                    key(case) {
                        UnitPageFrame(chart, unit(), !wide, {}, selectedTab = "budget", tabs = listOf("state", "tasks", "budget")) {
                            UnitBudgetPanel(chart, unit(), readings(case, chart)) {}
                        }
                    }
                }
            }
        }
        for (each in listOf("unit", "over", "teams", "weeks", "loading", "failed")) {
            compose.runOnIdle { case = each }
            compose.waitForIdle()
            shot(view, "$each-$suffix")
            if (each in listOf("unit", "over", "teams") && !wide) {
                compose.onNodeWithTag("unit-page").performScrollToNode(hasTestTag(if (each == "over") "budget-over-allocation" else "budget-breakdown"))
                compose.waitForIdle()
                shot(view, "$each-below-$suffix")
            }
        }
    }

    private fun shot(view: View, name: String) {
        val directory = File(System.getProperty("agency.captures"), "unit-budget").apply { mkdirs() }
        compose.runOnIdle {
            val bitmap = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)
            view.draw(Canvas(bitmap))
            File(directory, "$name.png").outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
            bitmap.recycle()
        }
    }

    private fun readings(case: String, chart: OrganizationChart): BudgetReadings {
        fun team(id: String) = chart.units.first { it.id == id }
        fun spend(vararg answers: Pair<String, BudgetRead<TeamBudget>>) = spendReadingOf(answers.map { (id, answer) -> team(id) to answer })
        val read = spend("product" to BudgetRead.Ready(teamBudget(84.5)), "app" to BudgetRead.Ready(teamBudget(170.0)),
            "web" to BudgetRead.Ready(teamBudget(260.25)), "studio" to BudgetRead.Ready(teamBudget(89.75)))
        val denied = Reading.Complete(BudgetRead.Denied)
        return when (case) {
            "unit" -> BudgetReadings(read, Reading.Complete(BudgetRead.Ready(unitBudgets(row("product", 604.5, 1000, given = 800),
                row("dev", 430.25, 500, BudgetState.WARNING, given = 600), row("studio", 89.75), row("app", 170.0, 200), row("web", 260.25, 400)))))
            "over" -> BudgetReadings(read, Reading.Complete(BudgetRead.Ready(unitBudgets(row("product", 604.5, 1000, given = 500),
                row("dev", 562.4, 500, BudgetState.OVER, given = 600), row("app", 170.0, 200, BudgetState.WARNING), row("web", 392.4, 400, BudgetState.WARNING)))))
            "teams" -> BudgetReadings(spend("product" to BudgetRead.Ready(teamBudget(84.5)), "app" to BudgetRead.Ready(teamBudget(170.0)),
                "web" to BudgetRead.Failed(Failure.TRANSPORT), "studio" to BudgetRead.Ready(teamBudget(89.75, partial = true))), denied)
            "weeks" -> BudgetReadings(spend("product" to BudgetRead.Ready(teamBudget(84.5)), "app" to BudgetRead.Ready(teamBudget(170.0, "2026-12-07")),
                "web" to BudgetRead.Ready(teamBudget(260.25)), "studio" to BudgetRead.Ready(teamBudget(89.75))), denied)
            "loading" -> BudgetReadings(Reading.Loading, Reading.Loading)
            else -> BudgetReadings(Reading.Unreadable(emptyList()), Reading.Complete(BudgetRead.Failed(Failure.TRANSPORT)))
        }
    }
}
