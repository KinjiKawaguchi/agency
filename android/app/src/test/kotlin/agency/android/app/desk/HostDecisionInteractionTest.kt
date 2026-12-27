package agency.android.app.desk

import agency.android.app.*
import agency.android.app.admission.Admission
import agency.android.app.decisions.*
import agency.android.app.enrollment.*
import agency.android.app.signing.*
import agency.android.client.node.DecisionReply
import agency.android.client.pairing.*
import agency.android.inbox.InboxTheme
import android.graphics.Bitmap
import android.graphics.Canvas
import android.view.View
import androidx.compose.runtime.SideEffect
import androidx.compose.ui.platform.LocalView
import android.view.inspector.WindowInspector
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import java.io.File
import java.time.Clock
import java.time.ZoneOffset
import kotlinx.coroutines.Dispatchers
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class HostDecisionInteractionTest {
    @get:Rule val compose = createComposeRule()
    private var renderedView: View? = null

    @Test fun phoneLight() = exercise("phone-light")
    @Test @Config(qualifiers = "en-w390dp-h844dp-night") fun phoneDark() = exercise("phone-dark")
    @Test @Config(qualifiers = "en-w1280dp-h900dp") fun wideLight() = exercise("wide-light")
    @Test @Config(qualifiers = "en-w1280dp-h900dp-night") fun wideDark() = exercise("wide-dark")

    @Test @Config(qualifiers = "en-w1280dp-h900dp")
    fun unapprovedOrgKeepsDecidingDisabledInTheConnectedHost() {
        val signing = SigningFixture()
        val node = FakeNode().apply {
            snapshot = snapshot.copy(me = snapshot.me.copy(rootChanges = listOf(
                agency.android.client.inbox.RootChange("change-one", "acme", "future", "Root change", "2026-12-01T00:00:00Z"))))
        }
        var prompts = 0
        val keys = FakeKeys()
        val factory = HostDecisionFactory(MemoryDecisionStore(), keys, signing.keys,
            DecisionAuthentication { signature, _ -> prompts++; signature }, { false }, {}, io = Dispatchers.Main)
        val model = HostModel(Admission { node }, Enrollment(keys), Dispatchers.Main, factory)
        compose.setContent { InboxTheme { HostScreen(model) } }
        try {
            compose.runOnIdle { model.connect("http://127.0.0.1:4700") }
            compose.onNodeWithText("Make a key?").performClick()
            compose.onNodeWithTag("answer-text").performScrollTo().performTextInput("My comment")
            compose.onNodeWithTag("decide").performScrollTo().assertIsNotEnabled()
            assertEquals(0, prompts); assertTrue(node.sent.isEmpty())
            compose.onNodeWithTag("inbox-list-scroll").performScrollToNode(hasText("Root change"))
            compose.onNodeWithText("Root change").performClick()
            compose.onNodeWithText("agency root-sign").assertExists()
            compose.onNodeWithTag("inbox-list-scroll").performScrollToNode(hasText("Make a key?"))
            compose.onNodeWithText("Make a key?").performClick()
            compose.onNodeWithText("agency root-sign").assertDoesNotExist()
            compose.onNodeWithTag("answer-text").assertTextContains("My comment")
        } finally { compose.runOnIdle { model.disconnect() } }
    }

    private fun exercise(name: String) {
        val signing = SigningFixture()
        val node = FakeNode().apply {
            snapshot = snapshot.copy(teams = snapshot.teams.map { it.copy(view = it.view.copy(requests = listOf(signing.item.request)),
                mine = listOf(signing.item.request.id)) })
            devices = DeviceList(listOf(OrgDevices("acme", listOf(Device("approved-android", signing.publicKey, "Android app")))), emptyList())
            send = { DecisionReply(302, null) }
        }
        val keys = FakeKeys().apply { existing = PairingIdentity(signing.publicKey, "local-id", "pairing-code") }
        val store = MemoryDecisionStore()
        var prompts = emptyList<SigningConfirmation>()
        val factory = HostDecisionFactory(store, keys, signing.keys, DecisionAuthentication { signature, prompt ->
            prompts = prompts + prompt; signature
        }, { true }, {}, Clock.fixed(node.now, ZoneOffset.UTC), Dispatchers.Main)
        val model = HostModel(Admission { node }, Enrollment(keys), Dispatchers.Main, factory)
        compose.setContent {
            val view = LocalView.current
            SideEffect { renderedView = view }
            InboxTheme { HostScreen(model) }
        }
        try {
            decide(model, name)
            compose.onNodeWithText("Your sign-in expired. Sign in again and this decision is sent.").assertExists()
            assertEquals(1, prompts.size)
            assertEquals("My complete comment", prompts.single().comment)
            assertEquals(1, store.entries.size)
            capture("decision-sign-in-$name")
            node.send = { DecisionReply(409, "This request is closed.") }
            compose.onNodeWithText("Sign in again").performScrollTo().performClick()
            compose.onNodeWithText("The node refused the decision.").assertExists()
            compose.onNodeWithText("This request is closed.").assertExists()
            assertEquals(2, node.sent.size)
            assertEquals(1, prompts.size)
            capture("decision-refused-$name")
            compose.onNodeWithContentDescription("Send again: Add a second agent").assertDoesNotExist()
            compose.onNodeWithContentDescription("Discard: Add a second agent").performScrollTo().performClick()
            compose.runOnIdle { assertTrue(store.entries.isEmpty()) }
            compose.onNodeWithText("Add a second agent").performClick()
            compose.onNodeWithTag("answer-text").assertTextContains("My complete comment")
        } finally { compose.runOnIdle { model.disconnect() } }
    }

    private fun decide(model: HostModel, name: String) {
        compose.runOnIdle { model.connect("http://127.0.0.1:4700") }
        compose.onNodeWithText("This device is approved for this org.").assertExists()
        compose.onNodeWithText("Add a second agent").performClick()
        compose.onNodeWithTag("option:yes").performScrollTo().performClick()
        compose.onNodeWithTag("answer-text").performScrollTo().performTextInput("My complete comment")
        compose.onNodeWithTag("decide").performScrollTo().performClick()
        compose.onNodeWithTag("decision-confirmation").assertIsDisplayed()
        compose.onNodeWithText("Note: My complete comment").assertExists()
        capture("decision-confirm-$name", "decision-confirmation")
        compose.onNodeWithTag("confirm-send").performScrollTo().performClick()
    }

    private fun capture(name: String, tag: String? = null) {
        val directory = System.getProperty("agency.captures")?.let(::File) ?: return
        directory.mkdirs()
        compose.runOnIdle {
            val view = if (tag == null) checkNotNull(renderedView)
                else WindowInspector.getGlobalWindowViews().last { it.isShown }
            val bitmap = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)
            view.draw(Canvas(bitmap))
            File(directory, "$name.png").outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
            bitmap.recycle()
        }
    }
}
