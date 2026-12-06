package agency.android.organization.state

import agency.android.client.node.Failure
import agency.android.client.organization.*
import agency.android.client.organization.state.*
import agency.android.client.reading.Reading
import agency.android.inbox.InboxTheme
import agency.android.organization.*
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
class UnitPageCaptureTest {
    @get:Rule val compose = createComposeRule()
    @Test fun phoneLight() = capture("ja", "phone-light", false, false)
    @Test @Config(qualifiers = "ja-w390dp-h844dp-night") fun phoneDark() = capture("ja", "phone-dark", true, false)
    @Test @Config(qualifiers = "ja-w1440dp-h900dp") fun wideLight() = capture("ja", "wide-light", false, true)
    @Test @Config(qualifiers = "ja-w1440dp-h900dp-night") fun wideDark() = capture("ja", "wide-dark", true, true)
    @Test @Config(qualifiers = "en-w390dp-h844dp") fun englishPhone() = capture("en", "phone-en", false, false)

    private fun capture(language: String, suffix: String, dark: Boolean, wide: Boolean) {
        var state by mutableStateOf("ready")
        lateinit var view: View
        val chart = sample(language)
        compose.setContent {
            view = LocalView.current
            InboxTheme(dark) {
                Row(Modifier.fillMaxSize()) {
                    if (wide) OrganizationTreeScreen(Reading.Complete(listOf(OrganizationBranch(
                        OrganizationRef("acme", "Acme"), Reading.Complete(ChartRead.Ready(chart))))), {}, null,
                        Modifier.width(360.dp))
                    val shown = if (state == "empty") chart.copy(units = chart.units.take(1), members = emptyList()) else chart
                    UnitPageFrame(shown, "product", !wide, {}) {
                        UnitStatePanel(shown, "product", agentReads(state), feeds(state, language))
                    }
                }
            }
        }
        for (case in listOf("ready", "loading", "partial", "empty")) {
            compose.runOnIdle { state = case }
            compose.onNodeWithTag("unit-page").assertExists()
            compose.waitForIdle()
            val directory = File(System.getProperty("agency.captures"), "unit-state").apply { mkdirs() }
            compose.runOnIdle {
                val bitmap = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)
                view.draw(Canvas(bitmap))
                File(directory, "$case-$suffix.png").outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
                bitmap.recycle()
            }
        }
    }
    private fun sample(language: String): OrganizationChart {
        val ja = language == "ja"
        val units = listOf(unit("product").copy(label = if (ja) "ものづくり" else "Product", head = "alice"),
            unit("app", "product").copy(label = if (ja) "アプリ" else "App", team = ChartTeam("node")),
            unit("site", "product").copy(label = if (ja) "サイト" else "Site", team = ChartTeam("node")))
        return chart(units = units).copy(members = listOf(
            ChartMember("alice", if (ja) "責任者の例" else "Example head", ChartMemberKind.PERSON, "member", "product", null, emptyList(), null),
            ChartMember("reviewer", if (ja) "レビュー担当" else "Reviewer", ChartMemberKind.AGENT, null, "app", null, emptyList(), "app"),
            ChartMember("writer", if (ja) "文書の担当" else "Writer", ChartMemberKind.AGENT, null, "site", null, emptyList(), "site")))
    }
    private fun agentReads(state: String): Map<String, UnitRead<List<AgentState>>> = when (state) {
        "loading" -> emptyMap()
        "partial" -> mapOf("app" to UnitRead.Ready(listOf(AgentState("reviewer", "reviewer", "working", null, ""))),
            "site" to UnitRead.Failed(Failure.TRANSPORT))
        else -> mapOf("app" to UnitRead.Ready(listOf(AgentState("reviewer", "reviewer", "working", null, ""))),
            "site" to UnitRead.Ready(listOf(AgentState("writer", "writer", "idle", null, ""))))
    }
    private fun feeds(state: String, language: String): Map<String, FlowReading> {
        if (state == "loading") return mapOf("app" to FlowReading(), "site" to FlowReading())
        val events = listOf(UnitEvent.Item("event-1", "2026-12-04T10:01:00Z", "statusChanged", "app#12",
            if (language == "ja") "画面の説明を分かりやすくする" else "Make the screen explanation clearer", null, "inProgress", "release"),
            UnitEvent.Message("event-2", "2026-12-04T10:02:00Z", "writer", "reviewer",
                if (language == "ja") "説明の確認をお願いします" else "Please check the explanation"))
        val ready = UnitRead.Ready(ActivityPage("2026-12-04T10:03:00Z", events, false, "2026-12-04T10:02:00Z"))
        return mapOf("app" to FlowReading().answered(ready), "site" to FlowReading().answered(
            if (state == "partial") UnitRead.Failed(Failure.TRANSPORT)
            else UnitRead.Ready(ActivityPage("2026-12-04T10:03:00Z", emptyList(), false, "2026-12-04T10:03:00Z"))))
    }
}
