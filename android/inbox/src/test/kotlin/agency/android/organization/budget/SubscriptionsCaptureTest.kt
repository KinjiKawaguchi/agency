package agency.android.organization.budget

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
class SubscriptionsCaptureTest {
    @get:Rule val compose = createComposeRule()
    @Test fun phoneLight() = capture("ja", "phone-light", false, false)
    @Test @Config(qualifiers = "ja-w390dp-h844dp-night") fun phoneDark() = capture("ja", "phone-dark", true, false)
    @Test @Config(qualifiers = "ja-w1440dp-h900dp") fun wideLight() = capture("ja", "wide-light", false, true)
    @Test @Config(qualifiers = "ja-w1440dp-h900dp-night") fun wideDark() = capture("ja", "wide-dark", true, true)
    @Test @Config(qualifiers = "en-w390dp-h844dp") fun englishPhone() = capture("en", "phone-en", false, false)
    @Test @Config(qualifiers = "en-w1440dp-h900dp-night") fun englishWideDark() = capture("en", "wide-en-dark", true, true)

    /** The section alone (the spend refused, no allocation), so that its nodes are what the capture holds. */
    private fun capture(language: String, suffix: String, dark: Boolean, wide: Boolean) {
        lateinit var view: View
        val ja = language == "ja"
        val names = mapOf("product" to if (ja) "ものづくり" else "Product", "dev" to if (ja) "開発" else "Development",
            "app" to if (ja) "アプリ" else "App", "web" to if (ja) "ウェブ" else "Web", "studio" to if (ja) "スタジオ" else "Studio",
            "labs" to if (ja) "研究" else "Labs")
        val chart = fundingChart().let { it.copy(units = it.units.map { unit -> unit.copy(label = names.getValue(unit.id)) }) }
        val readings = BudgetReadings(Reading.Complete(TeamSpend.Refused), Reading.Complete(BudgetRead.Denied),
            Reading.Complete(BudgetRead.Ready(sampleFunding())))
        compose.setContent {
            view = LocalView.current
            InboxTheme(dark) {
                Row(Modifier.fillMaxSize()) {
                    if (wide) OrganizationTreeScreen(Reading.Complete(listOf(OrganizationBranch(
                        OrganizationRef("acme", "Acme"), Reading.Complete(ChartRead.Ready(chart))))), {}, null, Modifier.width(360.dp))
                    UnitPageFrame(chart, "product", !wide, {}, selectedTab = "budget", tabs = listOf("state", "tasks", "budget")) {
                        UnitBudgetPanel(chart, "product", readings, FUNDING_NOW) {}
                    }
                }
            }
        }
        compose.waitForIdle()
        shot(view, "nodes-$suffix")
        for (node in listOf("bob", "carol")) {
            compose.onNodeWithTag("unit-page").performScrollToNode(hasTestTag("budget-node-$node"))
            compose.waitForIdle()
            shot(view, "nodes-$node-$suffix")
        }
    }

    private fun shot(view: View, name: String) {
        val directory = File(System.getProperty("agency.captures"), "unit-subscriptions").apply { mkdirs() }
        compose.runOnIdle {
            val bitmap = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)
            view.draw(Canvas(bitmap))
            File(directory, "$name.png").outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
            bitmap.recycle()
        }
    }
}
