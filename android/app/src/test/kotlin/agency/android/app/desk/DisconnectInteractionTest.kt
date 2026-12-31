package agency.android.app.desk

import agency.android.app.*
import agency.android.app.admission.Admission
import agency.android.app.decisions.*
import agency.android.app.enrollment.*
import agency.android.app.signing.*
import agency.android.client.pairing.*
import agency.android.inbox.InboxTheme
import android.graphics.Bitmap
import android.graphics.Canvas
import android.view.inspector.WindowInspector
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import kotlinx.coroutines.Dispatchers
import org.junit.Assert.*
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
class DisconnectInteractionTest {
    @get:Rule val compose = createComposeRule()

    @Test fun phoneLight() = exercise("phone-light")
    @Test @Config(qualifiers = "ja-w360dp-h800dp-night") fun phoneDark() = exercise("phone-dark")
    @Test @Config(qualifiers = "ja-w1280dp-h900dp") fun wideLight() = exercise("wide-light")
    @Test @Config(qualifiers = "ja-w1280dp-h900dp-night") fun wideDark() = exercise("wide-dark")

    private fun exercise(name: String) {
        val f = OutboxFixture()
        val store = MemoryDecisionStore().apply { entries = listOf(f.kept) }
        val keys = FakeKeys().apply { existing = PairingIdentity(f.publicKey, "local", "code") }
        // An answer the app cannot read (1xx) leaves the kept decision unconfirmed: still kept and counted, and not sent again by itself.
        val node = FakeNode().apply {
            devices = DeviceList(listOf(OrgDevices("acme", listOf(Device("approved-android", f.publicKey, "Android app")))), emptyList())
            send = { agency.android.client.node.DecisionReply(100, null) }
        }
        val factory = HostDecisionFactory(store, keys, SigningFixture().keys, DecisionAuthentication { _, _ -> error("No signing") },
            { true }, {}, f.clock, Dispatchers.Main)
        val model = HostModel(Admission { node }, Enrollment(keys), Dispatchers.Main, factory)
        compose.setContent { InboxTheme { HostScreen(model) } }
        try {
            compose.runOnIdle { model.connect(f.scope.origin) }
            compose.onNodeWithText("設定").performClick()
            compose.onNodeWithText("ホームノード").performClick()
            compose.onNodeWithText("ホームノードを変更").performScrollTo().performClick()
            compose.onNodeWithText("ホームノードを変更しますか？").assertIsDisplayed()
            compose.onNodeWithText("ホームノードが受け取ったことを確認できていない決定が 1 件あります。ホームノードを変更すると、このアプリに残した決定を破棄し、これ以上送りません。ホームノードがすでに受け取った決定は、取り消せません。").assertIsDisplayed()
            compose.onNodeWithText("決定を破棄してホームノードを変更").assertIsDisplayed()
            capture("disconnect-$name")
            compose.onNodeWithText("やめる").performClick()
            compose.runOnIdle { assertEquals(1, store.entries.size); assertEquals(f.scope.origin, model.state.value.address) }
            compose.onNodeWithText("ホームノードを変更").performClick()
            compose.onNodeWithText("決定を破棄してホームノードを変更").performClick()
            compose.runOnIdle { assertTrue(store.entries.isEmpty()); assertNull(model.state.value.address) }
        } finally { compose.runOnIdle { model.disconnect() } }
    }

    @Test fun unreadablePhone() {
        compose.setContent { InboxTheme { DisconnectDialog(disconnectReading(DisconnectSnapshot(null, emptySet(), emptySet())), {}, {}) } }
        compose.onNodeWithText("このアプリに残した決定の数を確認できませんでした。ホームノードを変更すると、残した決定を破棄し、これ以上送りません。ホームノードがすでに受け取った決定は、取り消せません。").assertIsDisplayed()
        compose.onNodeWithText("決定を破棄してホームノードを変更").assertIsDisplayed()
        capture("disconnect-unreadable-phone-light")
    }

    @Test @Config(qualifiers = "en-w360dp-h800dp") fun englishUsesSingularAndPlural() {
        var count by androidx.compose.runtime.mutableStateOf(1)
        compose.setContent { InboxTheme {
            DisconnectDialog(disconnectReading(DisconnectSnapshot((1..count).map { it.toString() }.toSet(), emptySet(), emptySet())), {}, {})
        } }
        compose.onNodeWithText("The home node has not confirmed taking 1 decision. Changing the home node discards the decisions kept in this app, and this app will not send them again. Decisions the home node has already taken cannot be recalled.").assertIsDisplayed()
        compose.runOnIdle { count = 2 }
        compose.onNodeWithText("The home node has not confirmed taking 2 decisions. Changing the home node discards the decisions kept in this app, and this app will not send them again. Decisions the home node has already taken cannot be recalled.").assertIsDisplayed()
        capture("disconnect-phone-en")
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
