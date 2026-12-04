package agency.android.app.desk

import agency.android.inbox.InboxTheme
import android.graphics.Bitmap
import android.graphics.Canvas
import android.view.inspector.WindowInspector
import androidx.compose.runtime.*
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "ja-w360dp-h800dp")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class DisconnectTalkCaptureTest {
    @get:Rule val compose = createComposeRule()
    @Test fun jaPhoneLight() = exercise("ja-phone-light", true)
    @Test @Config(qualifiers = "ja-w360dp-h800dp-night") fun jaPhoneDark() = exercise("ja-phone-dark", true)
    @Test @Config(qualifiers = "ja-w1280dp-h900dp") fun jaWideLight() = exercise("ja-wide-light", true)
    @Test @Config(qualifiers = "ja-w1280dp-h900dp-night") fun jaWideDark() = exercise("ja-wide-dark", true)
    @Test @Config(qualifiers = "en-w360dp-h800dp") fun enPhoneLight() = exercise("en-phone-light", false)
    @Test @Config(qualifiers = "en-w360dp-h800dp-night") fun enPhoneDark() = exercise("en-phone-dark", false)
    @Test @Config(qualifiers = "en-w1280dp-h900dp") fun enWideLight() = exercise("en-wide-light", false)
    @Test @Config(qualifiers = "en-w1280dp-h900dp-night") fun enWideDark() = exercise("en-wide-dark", false)

    @Test @Config(qualifiers = "ja-w360dp-h480dp") fun jaShortPhone() = exercise("ja-short-phone", true)
    @Test @Config(qualifiers = "en-w360dp-h480dp-night") fun enShortPhone() = exercise("en-short-phone", false)

    private fun exercise(name: String, ja: Boolean) {
        var snapshot by mutableStateOf(DisconnectSnapshot(setOf("decision"), setOf("message"), setOf("draft")))
        compose.setContent { InboxTheme { DisconnectDialog(DisconnectPrompt.Confirm(snapshot), {}, {}) } }
        compose.onNodeWithText((if (ja) DisconnectTalkWords.ja else DisconnectTalkWords.en)[7]).assertIsDisplayed()
        capture("$name-known-top")
        compose.onNodeWithText(DisconnectTalkWords.drafts(ja)).performScrollTo().assertIsDisplayed()
        capture("$name-known-bottom")
        compose.runOnIdle { snapshot = DisconnectSnapshot(emptySet(), null, null) }
        compose.onNodeWithText(DisconnectTalkWords.message(ja, null)).assertIsDisplayed()
        capture("$name-unreadable-top")
        compose.onNodeWithText(DisconnectTalkWords.drafts(ja)).performScrollTo().assertIsDisplayed()
        capture("$name-unreadable-bottom")
    }

    private fun capture(name: String) {
        val directory = System.getProperty("agency.captures")?.let(::File) ?: return
        directory.mkdirs()
        compose.runOnIdle {
            val view = WindowInspector.getGlobalWindowViews().last { it.isShown }
            val bitmap = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)
            view.draw(Canvas(bitmap))
            File(directory, "disconnect-talk-$name.png").outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
            bitmap.recycle()
        }
    }
}
