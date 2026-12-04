package agency.android.app.settings.voice

import agency.android.inbox.InboxTheme
import agency.android.talk.voice.*
import android.graphics.Bitmap
import android.graphics.Canvas
import android.view.View
import androidx.compose.runtime.*
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.font.FontWeight
import org.junit.Assert.assertEquals
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import java.io.File
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class VoiceSettingsRowTest {
    @get:Rule val compose = createComposeRule()
    private val preferences = VoicePreferences(object : VoiceChoiceStore {
        override fun read(): String? = null
        override fun write(value: String) = Unit
    })
    @Test fun englishRowNamesTheInputGroupAndShowsTheCurrentChoiceAtTheEnd() = check("en")
    @Test @Config(qualifiers = "ja-w390dp-h844dp")
    fun japaneseRowNamesTheInputGroupAndShowsTheCurrentChoiceAtTheEnd() = check("ja")

    private fun check(language: String) {
        val ja = language == "ja"
        val title = if (ja) "声で入力" else "Voice input"
        val on = if (ja) "オン" else "On"
        var availability by mutableStateOf(VoiceAvailability.BOTH)
        lateinit var view: View
        compose.setContent {
            view = LocalView.current
            InboxTheme { VoiceSettingsDestination(preferences, availability, null, true) { null } }
        }
        compose.onNodeWithText(if (ja) "設定" else "Settings").assertDoesNotExist()
        compose.onAllNodes(isHeading()).assertCountEquals(1)
        compose.onNode(hasText(if (ja) "入力" else "Input") and isHeading()).assertExists()
        assertHeading(title)
        assertEnd(title, "$on · ${if (ja) "日本語" else "English"}")
        capture(view, "$language-on")
        compose.runOnIdle { preferences.setLanguage(if (ja) VoiceLanguage.ENGLISH else VoiceLanguage.JAPANESE) }
        assertEnd(title, "$on · ${if (ja) "English" else "日本語"}")
        compose.runOnIdle { preferences.setEnabled(false) }
        assertEnd(title, if (ja) "オフ" else "Off")
        compose.onNodeWithText("日本語", substring = true).assertDoesNotExist()
        compose.onNodeWithText("English", substring = true).assertDoesNotExist()
        capture(view, "$language-off")
        compose.runOnIdle { availability = VoiceAvailability.UNAVAILABLE }
        assertEnd(title, if (ja) "使えません" else "Not available")
        capture(view, "$language-unavailable")
        compose.onNodeWithText(title).performClick()
        compose.onNodeWithTag("voice-enabled").assertDoesNotExist()
    }
    private fun assertHeading(title: String) {
        val heading = compose.onNode(isHeading())
        val label = compose.onNodeWithText(title, useUnmergedTree = true).fetchSemanticsNode().boundsInRoot
        assertEquals("Heading and row name share the left edge", heading.fetchSemanticsNode().boundsInRoot.left,
            label.left, 0f)
        val layouts = mutableListOf<TextLayoutResult>()
        heading.performSemanticsAction(SemanticsActions.GetTextLayoutResult) { it(layouts) }
        assertEquals("Both languages use regular weight", FontWeight.Normal, layouts.single().layoutInput.style.fontWeight)
    }
    private fun assertEnd(title: String, value: String) {
        val label = compose.onNodeWithText(title, useUnmergedTree = true).fetchSemanticsNode().boundsInRoot
        val state = compose.onNodeWithText(value, useUnmergedTree = true).fetchSemanticsNode().boundsInRoot
        val row = compose.onNodeWithText(title).fetchSemanticsNode().boundsInRoot
        assertTrue("The state is at the end of the row", row.right - state.right < row.width / 10)
        assertTrue("The state follows the row name", state.left > label.right)
        assertTrue("The state shares the row", state.center.y == label.center.y)
    }
    private fun capture(view: View, name: String) {
        val directory = File(System.getProperty("agency.captures"), "settings-row").apply { mkdirs() }
        compose.runOnIdle {
            val bitmap = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)
            view.draw(Canvas(bitmap))
            File(directory, "$name.png").outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
            bitmap.recycle()
        }
    }
}
