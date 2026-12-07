package agency.android.organization.tasks

import agency.android.client.reading.Reading
import agency.android.client.node.Failure
import agency.android.client.organization.*
import agency.android.client.organization.tasks.*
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
class UnitTasksCaptureTest {
    @get:Rule val compose = createComposeRule()
    @Test fun phoneLight() = capture("ja", "phone-light", false, false)
    @Test @Config(qualifiers = "ja-w390dp-h844dp-night") fun phoneDark() = capture("ja", "phone-dark", true, false)
    @Test @Config(qualifiers = "ja-w1440dp-h900dp") fun wideLight() = capture("ja", "wide-light", false, true)
    @Test @Config(qualifiers = "ja-w1440dp-h900dp-night") fun wideDark() = capture("ja", "wide-dark", true, true)
    @Test @Config(qualifiers = "en-w390dp-h844dp") fun englishPhone() = capture("en", "phone-en", false, false)

    private fun capture(language: String, suffix: String, dark: Boolean, wide: Boolean) {
        var state by mutableStateOf("ready")
        lateinit var view: View
        val chart = chart().copy(units = chart().units.filter { it.id in listOf("root", "app", "site") }.map {
            it.copy(label = if (it.id == "root") (if (language == "ja") "ものづくり" else "Product") else it.label)
        })
        compose.setContent {
            view = LocalView.current
            InboxTheme(dark) {
                Row(Modifier.fillMaxSize()) {
                    if (wide) OrganizationTreeScreen(Reading.Complete(listOf(OrganizationBranch(
                        OrganizationRef("acme", "Acme"), Reading.Complete(ChartRead.Ready(chart))))), {}, null, Modifier.width(360.dp))
                    UnitPageFrame(chart, "root", !wide, {}, selectedTab = "tasks", tabs = listOf("state", "tasks")) {
                        key(state) { UnitTasksPanel(chart, "root", answer(state, language)) {} }
                    }
                }
            }
        }
        for (case in listOf("ready", "partial", "loading", "empty", "failed", "projects")) {
            compose.runOnIdle { state = case }
            compose.waitForIdle()
            if (case == "projects") compose.onNodeWithText(if (language == "ja") "プロジェクト 1" else "Projects 1").performClick()
            compose.waitForIdle()
            val directory = File(System.getProperty("agency.captures"), "unit-tasks").apply { mkdirs() }
            compose.runOnIdle {
                val bitmap = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)
                view.draw(Canvas(bitmap))
                File(directory, "$case-$suffix.png").outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
                bitmap.recycle()
            }
        }
    }
    private fun answer(case: String, language: String): TasksReading {
        if (case == "loading") return Reading.Loading
        if (case == "failed") return Reading.Complete(TasksRead.Failed(Failure.TRANSPORT))
        val ja = language == "ja"
        val tasks = listOf(item("#12", "inProgress", "high", "writer").copy(title = if (ja) "画面の説明を分かりやすくする" else "Make the screen explanation clearer"),
            item("#13", "next", "medium").copy(title = if (ja) "検索の結果を確かめる" else "Check the search results"),
            item("#14", "done", "low").copy(title = if (ja) "入力欄を整える" else "Arrange the input field"))
        val project = TaskProject(item("#10", "inProgress", "high", "reviewer").copy(title = if (ja) "読みやすい画面" else "Readable screens"), tasks)
        val team = TeamTasks("app", if (case == "empty") emptyList() else listOf(project), emptyList())
        return ready(OrgTasks("acme", if (case == "partial") listOf(team) else listOf(team, TeamTasks("site", emptyList(), emptyList())),
            if (case == "partial") setOf("site") else emptySet()))
    }
}
