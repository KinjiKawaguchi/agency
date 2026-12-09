package agency.android.organization.state

import agency.android.inbox.InboxTheme
import agency.android.organization.goal.goalChart
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** The five tabs a unit page can have, and the selected one, are in view on a phone in both languages: the row does not hide the last tab. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class UnitPageTabsFitTest {
    @get:Rule val compose = createComposeRule()

    private fun everyTabIsInView(selected: String) {
        compose.setContent {
            InboxTheme { UnitPageFrame(goalChart(), "dev", true, {}, selected, listOf("state", "tasks", "budget", "goal", "results")) {} }
        }
        val page = compose.onNodeWithTag("unit-page").fetchSemanticsNode().boundsInRoot
        val tabs = compose.onAllNodes(isSelectable()).fetchSemanticsNodes()
        assertEquals(5, tabs.size)
        tabs.forEach { assertTrue("a tab is cut off: ${it.boundsInRoot} in $page", it.boundsInRoot.left >= page.left && it.boundsInRoot.right <= page.right) }
        compose.onNode(isSelectable() and isSelected()).assertIsDisplayed()
    }

    @Test fun inEnglishTheLastTabIsInView() = everyTabIsInView("results")

    @Test @Config(sdk = [35], qualifiers = "ja-w390dp-h844dp") fun inJapaneseTheLastTabIsInView() = everyTabIsInView("results")

    @Test fun aTabIsAtLeastAFingerTall() {
        compose.setContent { InboxTheme { UnitPageFrame(goalChart(), "dev", true, {}, "state", listOf("state", "goal")) {} } }
        val density = compose.density.density
        compose.onAllNodes(isSelectable()).fetchSemanticsNodes().forEach {
            assertTrue("${it.boundsInRoot.height / density}dp", it.boundsInRoot.height / density >= 48f)
        }
    }
}
