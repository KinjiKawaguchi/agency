package agency.android.app.desk

import agency.android.app.*
import agency.android.app.admission.*
import agency.android.app.enrollment.Enrollment
import agency.android.client.organization.*
import agency.android.inbox.InboxTheme
import agency.android.talk.TalkWords
import android.graphics.Bitmap
import android.graphics.Canvas
import android.view.View
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "ja-w390dp-h844dp", application = AgencyApplication::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class HostShellCaptureTest {
    @get:Rule val compose = createComposeRule()
    @Test fun phoneLight() = capture("ja", "phone-light", false)
    @Test @Config(qualifiers = "ja-w390dp-h844dp-night") fun phoneDark() = capture("ja", "phone-dark", true)
    @Test @Config(qualifiers = "ja-w900dp-h900dp") fun wideLight() = capture("ja", "wide-light", false)
    @Test @Config(qualifiers = "ja-w900dp-h900dp-night") fun wideDark() = capture("ja", "wide-dark", true)
    @Test @Config(qualifiers = "en-w390dp-h844dp") fun englishPhone() = capture("en", "phone-en", false)

    private fun capture(language: String, suffix: String, dark: Boolean) {
        TalkTestNode().use { server ->
            val fake = FakeNode()
            val node = object : HomeNode by fake, ConversationHomeNode, OrganizationHomeNode {
                override val organizationSession = MutableStateFlow<Any>(Any())
                override fun conversations() = server.client()
                override fun organizations(): Organizations = object : Organizations {
                    override val account = "owner"
                    override val isGuest = false
                    override val organizations = listOf(OrganizationRef("acme", "Acme"))
                    override fun chart(org: String): ChartRead = ChartRead.Ready(OrganizationChart(org, "Acme", 1, 2,
                        null, null, listOf(unit("product", if (language == "ja") "ものづくり" else "Product"),
                            unit("app", if (language == "ja") "アプリ" else "App", "product"),
                            unit("design", if (language == "ja") "画面の設計" else "Design", "app")), emptyList()))
                }
            }
            val model = HostModel(Admission { node }, Enrollment(FakeKeys()), Dispatchers.Main)
            lateinit var view: View
            compose.setContent { view = LocalView.current; InboxTheme(dark = dark) { HostScreen(model) } }
            compose.runOnIdle { model.connect("http://127.0.0.1:4700") }
            val words = TalkWords.forLanguage(language)
            for (entry in listOf("inbox", "talk", "organization", "settings")) {
                compose.onNode(hasText(words.text("nav.$entry")) and isSelectable()).performClick()
                if (entry == "talk") compose.waitUntil(5_000) {
                    compose.onAllNodesWithTag("talk-skeleton").fetchSemanticsNodes().isEmpty()
                }
                if (entry == "organization") compose.waitUntil(5_000) {
                    compose.onAllNodesWithText("Acme").fetchSemanticsNodes().isNotEmpty()
                }
                compose.waitForIdle()
                save(view, "$entry-$suffix")
            }
            compose.runOnIdle { model.disconnect() }
        }
    }
    private fun unit(id: String, label: String, parent: String? = null) =
        ChartUnit(id, label, parent, null, null, ChartHolds(0, 0), null, null)
    private fun save(view: View, name: String) {
        val directory = File(System.getProperty("agency.captures"), "shell").apply { mkdirs() }
        compose.runOnIdle {
            val bitmap = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)
            view.draw(Canvas(bitmap))
            File(directory, "$name.png").outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
            bitmap.recycle()
        }
    }
}
