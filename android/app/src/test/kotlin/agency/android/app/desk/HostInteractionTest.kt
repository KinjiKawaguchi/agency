package agency.android.app.desk

import agency.android.app.*
import agency.android.app.admission.Admission
import agency.android.app.enrollment.Enrollment
import agency.android.client.inbox.RootChange
import agency.android.inbox.InboxTheme
import android.graphics.Bitmap
import android.graphics.Canvas
import android.view.View
import androidx.compose.runtime.SideEffect
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import kotlinx.coroutines.Dispatchers
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class HostInteractionTest {
    @get:Rule val compose = createComposeRule()
    private var renderedView: View? = null

    @Test fun realLauncherStartsAndRecreatesWithoutANodeOrKeystoreAccess() {
        Robolectric.buildActivity(MainActivity::class.java).use { controller ->
            controller.setup().visible()
            assertFalse(controller.get().isFinishing)
            controller.recreate()
            assertFalse(controller.get().isFinishing)
        }
    }

    @Test fun setupConnectsToTheInboxWithoutCreatingAKeyAndChangingNodeReturnsToSetup() {
        val node = FakeNode()
        val keys = FakeKeys()
        val model = HostModel(Admission { node }, Enrollment(keys), Dispatchers.Main)
        show(model)
        compose.onNodeWithText("Agency").assertExists()
        compose.onNodeWithTag("connect").assertIsNotEnabled()
        assertEquals(0, node.reads)
        capture("setup")
        compose.onNodeWithTag("home-address").performTextInput("http://127.0.0.1:4700")
        compose.onNodeWithTag("connect").performClick()
        compose.onNodeWithText("Make a key?").assertExists()
        compose.onNodeWithTag("add-device").assertExists()
        assertTrue(keys.created.isEmpty())
        capture("inbox-unpaired")
        compose.onNodeWithText("Make a key?").performClick()
        compose.onNodeWithText("Change home node").performClick()
        compose.onNodeWithText("Agency").assertExists()
        compose.onNodeWithText("Make a key?").assertDoesNotExist()
        model.disconnect()
    }

    @Test fun approvalStaysWaitingAndRootChangesOpenTheirNodeInstructions() {
        val node = FakeNode()
        node.snapshot = node.snapshot.copy(me = node.snapshot.me.copy(rootChanges = listOf(
            RootChange("change-one", "acme", "future", "Root change", "2026-12-01T00:00:00Z"))))
        val model = HostModel(Admission { node }, Enrollment(FakeKeys()), Dispatchers.Main)
        show(model)
        compose.onNodeWithTag("home-address").performTextInput("http://127.0.0.1:4700")
        compose.onNodeWithTag("connect").performClick()
        compose.onNodeWithTag("add-device").performClick()
        compose.onNodeWithTag("pairing-code").assertTextEquals(identity().pairingCode)
        compose.onNodeWithText("This device is approved for this org.").assertDoesNotExist()
        capture("pairing-waiting")
        compose.onNodeWithTag("inbox-list-scroll").performScrollToNode(hasText("Root change"))
        compose.onNodeWithText("Root change").performClick()
        compose.onNodeWithText("agency root-sign").assertExists()
        compose.onNodeWithText("Back to inbox").performClick()
        compose.onNodeWithTag("inbox-list-scroll").performScrollToNode(hasText("Make a key?"))
        compose.onNodeWithText("Make a key?").assertExists()
        model.disconnect()
    }

    private fun capture(name: String) {
        val directory = System.getProperty("agency.captures")?.let(::File) ?: return
        directory.mkdirs()
        compose.runOnIdle {
            val view = checkNotNull(renderedView)
            val bitmap = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)
            view.draw(Canvas(bitmap))
            File(directory, "$name.png").outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
            bitmap.recycle()
        }
    }

    private fun show(model: HostModel) {
        compose.setContent {
            val view = LocalView.current
            SideEffect { renderedView = view }
            InboxTheme { HostScreen(model) }
        }
    }
}
