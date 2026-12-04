package agency.android.app.desk

import agency.android.app.*
import agency.android.app.admission.Admission
import agency.android.app.enrollment.Enrollment
import agency.android.app.talk.drafts.*
import agency.android.app.talk.outbox.*
import agency.android.app.talk.storage.HostTalkStorage
import agency.android.app.talk.storage.FileTalkRetirements
import agency.android.inbox.InboxTheme
import android.graphics.Bitmap
import android.graphics.Canvas
import android.view.inspector.WindowInspector
import androidx.compose.ui.semantics.*
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import java.io.File
import kotlinx.coroutines.Dispatchers
import org.junit.*
import org.junit.Assert.*
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "ja-w390dp-h844dp")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class TalkRetirementWordsCriteriaTest {
    @get:Rule val compose = createComposeRule()
    @get:Rule val temporary = TemporaryFolder()
    @Test fun jaPhoneLight() = exercise("ja-phone-light", true)
    @Test @Config(qualifiers = "ja-w390dp-h844dp-night") fun jaPhoneDark() = exercise("ja-phone-dark", true)
    @Test @Config(qualifiers = "ja-w1280dp-h900dp") fun jaWideLight() = exercise("ja-wide-light", true)
    @Test @Config(qualifiers = "ja-w1280dp-h900dp-night") fun jaWideDark() = exercise("ja-wide-dark", true)
    @Test @Config(qualifiers = "en-w390dp-h844dp") fun enPhoneLight() = exercise("en-phone-light", false)
    @Test @Config(qualifiers = "en-w390dp-h844dp-night") fun enPhoneDark() = exercise("en-phone-dark", false)
    @Test @Config(qualifiers = "en-w1280dp-h900dp") fun enWideLight() = exercise("en-wide-light", false)
    @Test @Config(qualifiers = "en-w1280dp-h900dp-night") fun enWideDark() = exercise("en-wide-dark", false)

    private fun exercise(name: String, ja: Boolean) {
        val f = RetirementWordsFixture(temporary.root)
        compose.setContent { InboxTheme { HostScreen(f.model) } }
        try {
            for (partial in listOf(false, true)) {
                f.partial = partial
                compose.runOnIdle { f.model.connect("https://example.test") }
                compose.runOnIdle { f.fail = true; f.model.disconnect() }
                val sentence = if (ja) JA else EN
                compose.onNodeWithText(sentence).assertIsDisplayed().assert(
                    SemanticsMatcher.expectValue(SemanticsProperties.LiveRegion, LiveRegionMode.Polite))
                compose.onNodeWithText(if (ja) "ホームノードを読み込めませんでした。接続を確認して、もう一度お試しください。"
                    else "The home node could not be read. Check the connection and try again.").assertDoesNotExist()
                capture("$name-${if (partial) "partial" else "none"}")
                compose.onNodeWithTag("home-address").performTextReplacement("https://example.test")
                val before = f.opens
                compose.onNodeWithTag("connect").performClick()
                compose.onNodeWithText(sentence).assertIsDisplayed()
                compose.runOnIdle { assertEquals(before, f.opens); f.fail = false }
                compose.onNodeWithTag("connect").performClick()
                compose.onNodeWithText(sentence).assertDoesNotExist()
                compose.runOnIdle { assertEquals(before + 1, f.opens); f.model.disconnect() }
            }
        } finally { compose.runOnIdle { f.fail = false; f.model.disconnect() } }
    }

    private fun capture(name: String) {
        val directory = System.getProperty("agency.captures")?.let(::File) ?: return
        directory.mkdirs()
        compose.runOnIdle {
            val view = WindowInspector.getGlobalWindowViews().last { it.isShown }
            val bitmap = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)
            view.draw(Canvas(bitmap))
            File(directory, "retirement-$name.png").outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
            bitmap.recycle()
        }
    }

    companion object {
        const val JA = "ホームノードとの接続は切れています。このアプリに残したメッセージと下書きの破棄が終わっていません。もう一度接続すると、破棄をやり直します。"
        const val EN = "This app is disconnected from the home node. Discarding the messages and drafts kept in this app is not finished. Connect again to try discarding them again."
    }
}

private class RetirementWordsFixture(directory: File) {
    var fail = false
    var partial = false
    var opens = 0
    private val messages = FileMessageStore(File(directory, "messages"), syncDirectory = {})
    private val drafts = FileMessageDraftStore(File(directory, "drafts"), syncDirectory = {})
    private val storage = HostTalkStorage(object : MessageStore by messages {
        override fun removeHome(origin: String) {
            if (fail && !partial) throw MessageStoreUnavailable()
            messages.removeHome(origin)
        }
    }, object : MessageDraftStore by drafts {
        override fun removeHome(origin: String) {
            if (fail) throw DraftUnavailable()
            drafts.removeHome(origin)
        }
    }, FileTalkRetirements(File(directory, "retirements"), syncDirectory = {}))
    val model = HostModel(Admission { opens++; FakeNode() }, Enrollment(FakeKeys()), Dispatchers.Main, talkStorage = storage)
}
