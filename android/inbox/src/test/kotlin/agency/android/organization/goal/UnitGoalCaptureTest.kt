package agency.android.organization.goal

import agency.android.client.organization.*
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
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.unit.dp
import java.io.File
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** Pictures of the 目標 tab for the pull request, with demo names only: a unit with its own targets, one with a reference above, and one with none. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "ja-w390dp-h844dp")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class UnitGoalCaptureTest {
    @get:Rule val compose = createComposeRule()
    @Test fun phoneLight() = capture("ja", "phone-light", false, false)
    @Test @Config(qualifiers = "ja-w390dp-h844dp-night") fun phoneDark() = capture("ja", "phone-dark", true, false)
    @Test @Config(qualifiers = "ja-w1440dp-h900dp") fun wideLight() = capture("ja", "wide-light", false, true)
    @Test @Config(qualifiers = "ja-w1440dp-h900dp-night") fun wideDark() = capture("ja", "wide-dark", true, true)
    @Test @Config(qualifiers = "en-w390dp-h844dp") fun englishPhone() = capture("en", "phone-en", false, false)
    @Test @Config(qualifiers = "en-w390dp-h844dp-night") fun englishPhoneDark() = capture("en", "phone-en-dark", true, false)

    private fun capture(language: String, suffix: String, dark: Boolean, wide: Boolean) {
        var unit by mutableStateOf("product")
        lateinit var view: View
        val ja = language == "ja"
        val names = mapOf("product" to if (ja) "プロダクト" else "Product", "dev" to if (ja) "開発" else "Development",
            "app" to if (ja) "アプリ" else "App", "studio" to if (ja) "スタジオ" else "Studio", "lab" to if (ja) "研究室" else "Lab")
        val kpiNames = mapOf("revenue" to if (ja) "売上" else "Revenue", "activation" to if (ja) "利用開始率" else "Activation",
            "response" to if (ja) "返信までの時間" else "Time to answer")
        val chart = goalChart().let { base ->
            base.copy(units = base.units.map { it.copy(label = names.getValue(it.id)) }, kpis = base.kpis.map { it.copy(label = kpiNames.getValue(it.id)) })
        }
        compose.setContent {
            view = LocalView.current
            InboxTheme(dark) {
                Row(Modifier.fillMaxSize()) {
                    if (wide) OrganizationTreeScreen(Reading.Complete(listOf(OrganizationBranch(
                        OrganizationRef("acme", "Acme"), Reading.Complete(ChartRead.Ready(chart))))), {}, null, Modifier.width(360.dp))
                    key(unit) {
                        UnitPageFrame(chart, unit, !wide, {}, selectedTab = "goal", tabs = listOf("state", "tasks", "budget", "goal")) {
                            UnitGoalPanel(chart, unit)
                        }
                    }
                }
            }
        }
        for (each in listOf("product", "dev", "app", "lab")) {
            compose.runOnIdle { unit = each }
            compose.waitForIdle()
            shot(view, "$each-$suffix")
        }
    }

    private fun shot(view: View, name: String) {
        val directory = File(System.getProperty("agency.captures"), "unit-goal").apply { mkdirs() }
        compose.runOnIdle {
            val bitmap = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)
            view.draw(Canvas(bitmap))
            File(directory, "$name.png").outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
            bitmap.recycle()
        }
    }
}
