package agency.android.shell

import agency.android.inbox.InboxTheme
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.unit.dp
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class AppShellTest {
    @get:Rule val compose = createComposeRule()
    @Test fun phoneKeepsTheEntriesBelowTheContentAndDisablesThemDuringDeparture() = check(false)
    @Test @Config(qualifiers = "en-w720dp-h900dp") fun boundaryWidthPlacesTheEntriesBesideTheContent() = check(true)
    @Test @Config(qualifiers = "ja-w719dp-h844dp") fun justBelowBoundaryIsStillTheBottomBar() = check(false)
    private fun check(wide: Boolean) {
        var selected by mutableStateOf(AppEntry.INBOX)
        var enabled by mutableStateOf(true)
        compose.setContent { InboxTheme { AppShell(selected, AppEntry.entries, enabled, { selected = it }) {
            Box(Modifier.fillMaxSize().testTag("destination"))
        } } }
        val menu = compose.onNodeWithTag(if (wide) "shell-rail" else "shell-bar").assertExists().fetchSemanticsNode().boundsInRoot
        val content = compose.onNodeWithTag("destination").fetchSemanticsNode().boundsInRoot
        assertTrue(if (wide) menu.right <= content.left else content.bottom <= menu.top)
        val tabs = compose.onAllNodes(isSelectable())
        tabs.assertCountEquals(4)
        tabs[1].assertWidthIsAtLeast(44.dp).assertHeightIsAtLeast(44.dp).performClick().assertIsSelected()
        compose.runOnIdle { assertEquals(AppEntry.TALK, selected); enabled = false }
        tabs[2].assertIsNotEnabled().performClick()
        compose.runOnIdle { assertEquals(AppEntry.TALK, selected) }
    }
}
