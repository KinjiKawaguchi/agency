package agency.android.app.desk

import agency.android.app.*
import agency.android.app.admission.*
import agency.android.app.admission.credentials.CredentialUnavailable
import agency.android.app.enrollment.Enrollment
import agency.android.client.node.NodeAddress
import agency.android.inbox.InboxTheme
import android.graphics.Bitmap
import android.graphics.Canvas
import android.view.inspector.WindowInspector
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import java.io.File
import kotlinx.coroutines.Dispatchers
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "ja-w390dp-h844dp")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class CredentialRecoveryInteractionTest {
    @get:Rule val compose = createComposeRule()

    @Test fun phoneLight() = exercise("phone-light")
    @Test @Config(qualifiers = "ja-w390dp-h844dp-night") fun phoneDark() = exercise("phone-dark")
    @Test @Config(qualifiers = "ja-w1280dp-h900dp") fun wideLight() = exercise("wide-light")
    @Test @Config(qualifiers = "ja-w1280dp-h900dp-night") fun wideDark() = exercise("wide-dark")

    @Test fun connectedPhoneExposesRecoveryActions() {
        val node = FakeNode()
        val model = HostModel(Admission { node }, Enrollment(FakeKeys()), Dispatchers.Main)
        compose.setContent { InboxTheme { HostScreen(model) } }
        try {
            compose.runOnIdle { model.connect("https://example.test") }
            compose.runOnIdle { node.onInbox = { throw CredentialUnavailable() }; model.refresh() }
            compose.onNodeWithTag("retry-credential").assertIsDisplayed()
            compose.onNodeWithTag("disconnect-credential").assertIsDisplayed()
            capture("credential-recovery-connected-phone-light")
            compose.runOnIdle { node.onInbox = null }
            compose.onNodeWithTag("retry-credential").performClick()
            compose.onNodeWithTag("retry-credential").assertDoesNotExist()
        } finally { compose.runOnIdle { model.disconnect() } }
    }

    private fun exercise(name: String) {
        var opens = 0
        var removals = 0
        val admission = object : Admission {
            override suspend fun open(address: NodeAddress): HomeNode { opens++; throw CredentialUnavailable() }
            override suspend fun forget(address: NodeAddress) { removals++ }
        }
        val model = HostModel(admission, Enrollment(FakeKeys()), Dispatchers.Main)
        compose.setContent { InboxTheme { HostScreen(model) } }
        try {
            compose.runOnIdle { model.connect("https://example.test") }
            compose.onNodeWithText("このアプリに残したサインイン情報を使えません。画面のロックを解除して、もう一度読み込んでください。それでも使えない場合は、接続を切ってから、もう一度サインインしてください。").assertIsDisplayed()
            compose.onNodeWithTag("retry-credential").assertIsDisplayed().performClick()
            compose.runOnIdle { assertEquals(2, opens); assertEquals(0, removals) }
            capture("credential-recovery-$name")
            compose.onNodeWithTag("disconnect-credential").assertIsDisplayed().performClick()
            compose.onNodeWithText("やめる").performClick()
            compose.runOnIdle { assertEquals(0, removals) }
            compose.onNodeWithTag("disconnect-credential").performClick()
            compose.onNodeWithText("決定を破棄してホームノードを変更").performClick()
            compose.onNodeWithTag("home-address").assertIsDisplayed()
            compose.runOnIdle { assertEquals(1, removals) }
        } finally { compose.runOnIdle { model.disconnect() } }
    }

    private fun capture(name: String) {
        val directory = System.getProperty("agency.captures")?.let(::File) ?: return
        directory.mkdirs()
        compose.runOnIdle {
            val view = WindowInspector.getGlobalWindowViews().last { it.isShown }
            val bitmap = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)
            view.draw(Canvas(bitmap))
            File(directory, "$name.png").outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
            bitmap.recycle()
        }
    }
}
