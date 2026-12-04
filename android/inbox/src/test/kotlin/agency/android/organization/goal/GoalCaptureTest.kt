package agency.android.organization.goal

import agency.android.client.node.Failure
import agency.android.client.organization.*
import agency.android.client.organization.outcomes.*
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
import androidx.compose.ui.semantics.SemanticsActions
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
class GoalCaptureTest {
    @get:Rule val compose = createComposeRule()
    @Test fun phoneLight() = capture("ja", "phone-light", false, false)
    @Test @Config(qualifiers = "ja-w390dp-h844dp-night") fun phoneDark() = capture("ja", "phone-dark", true, false)
    @Test @Config(qualifiers = "ja-w1440dp-h900dp") fun wideLight() = capture("ja", "wide-light", false, true)
    @Test @Config(qualifiers = "ja-w1440dp-h900dp-night") fun wideDark() = capture("ja", "wide-dark", true, true)
    @Test @Config(qualifiers = "en-w390dp-h844dp") fun englishPhone() = capture("en", "phone-en", false, false)

    private fun capture(language: String, suffix: String, dark: Boolean, wide: Boolean) {
        var state by mutableStateOf("ready")
        lateinit var view: View
        val chart = captureChart(language)
        compose.setContent {
            view = LocalView.current
            InboxTheme(dark) { Row(Modifier.fillMaxSize()) {
                if (wide) OrganizationTreeScreen(OrganizationTreeRead.Ready(listOf(OrganizationBranch(
                    OrganizationRef("acme", "Acme"), OrganizationBranchRead.Answer(ChartRead.Ready(chart))))), {}, null, Modifier.width(360.dp))
                key(state) { UnitPageFrame(chart, if (state == "empty") "other" else "app", !wide, {},
                    selectedTab = "goal", tasksVisible = true, budgetVisible = true, goalVisible = true) {
                    GoalPanel(chart, if (state == "empty") "other" else "app", numbers(state, chart))
                } }
            } }
        }
        for (case in listOf("ready", "negative", "empty", "loading", "failed", "denied", "no-numbers")) {
            compose.runOnIdle { state = case }; compose.waitForIdle()
            compose.onNodeWithTag("unit-page").performSemanticsAction(SemanticsActions.ScrollBy) { it(0f, -10000f) }
            compose.onNode(hasText(if (language == "ja") "目標" else "Targets", substring = false) and isSelectable()).performScrollTo()
            compose.waitForIdle(); save(view, "$case-$suffix")
            if (case == "ready") {
                compose.onNodeWithText(if (language == "ja") "上の単位の目標は、参考として出します。下の単位が受け継ぐものではありません。" else
                    "A target of an upper unit is shown as a reference. A unit does not inherit it.").performScrollTo()
                compose.waitForIdle(); save(view, "lower-$suffix")
            }
        }
    }
    private fun save(view: View, name: String) {
        val directory = File(System.getProperty("agency.captures"), "unit-goal").apply { mkdirs() }
        compose.runOnIdle {
            val bitmap = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)
            view.draw(Canvas(bitmap)); File(directory, "$name.png").outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
            bitmap.recycle()
        }
    }
    private fun captureChart(language: String): OrganizationChart {
        val ja = language == "ja"
        return goalChart().copy(units = goalChart().units.filter { it.id != "child" }.map {
            it.copy(label = if (ja) when (it.id) { "root" -> "ものづくり"; "product" -> "製品"; "app" -> "アプリ"; else -> "調査" }
                else when (it.id) { "root" -> "Product"; "product" -> "Development"; "app" -> "App"; else -> "Research" })
        }, kpis = listOf(kpi("sales", "money").copy(label = if (ja) "売上" else "Revenue", currency = "USD"),
            kpi("rate", "percent").copy(label = if (ja) "利用率" else "Activation")))
    }
    private fun numbers(case: String, chart: OrganizationChart): GoalNumbers {
        if (case == "loading") return GoalNumbers.Loading
        if (case == "failed") return GoalNumbers.Answer(OutcomesRead.Failed(Failure.TRANSPORT))
        if (case == "denied") return GoalNumbers.Answer(OutcomesRead.Denied)
        val series = chart.kpis!!.map { info -> KpiSeries(info, if (case == "no-numbers") emptyList() else
            (0..89).filter { it !in 30..40 }.map { day -> KpiPoint(java.time.LocalDate.parse("2026-09-02").plusDays(day.toLong()).toString(),
                if (case == "negative") -2.5 + day / 20.0 else 10.0 + day / 3.0 + (day % 7)) }) }
        val compact = if (case == "negative") series.map { it.copy(points = it.points.takeLast(5).mapIndexed { i, point -> point.copy(value = i - 2.5) }) } else series
        return GoalNumbers.Answer(OutcomesRead.Ready(Outcomes("acme", 90, "2026-09-02", "2026-11-30", compact)))
    }
}
