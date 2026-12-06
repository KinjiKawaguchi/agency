package agency.android.organization

import agency.android.client.organization.*
import agency.android.client.reading.Reading
import agency.android.inbox.InboxTheme
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.unit.dp
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class TreeBrowseOnlyTest {
    @get:Rule val compose = createComposeRule()
    @Test fun namesHaveNoActionAndOnlyTheChevronFolds() {
        val ready: OrganizationTreeRead = Reading.Complete(listOf(OrganizationBranch(OrganizationRef("one", "One"),
            Reading.Complete(ChartRead.Ready(chart("one"))))))
        compose.setContent { InboxTheme { OrganizationTreeScreen(ready, {}, null) } }
        compose.onNodeWithText("Product").assertHasNoClickAction().performTouchInput { click() }
        compose.onNodeWithText("App").assertExists().assertHasNoClickAction()
        compose.onNodeWithContentDescription("Fold Product").assertWidthIsAtLeast(44.dp)
            .assertHeightIsAtLeast(44.dp).performClick()
        compose.onNodeWithText("App").assertDoesNotExist()
        compose.onNodeWithContentDescription("Open Product").performClick()
        compose.onNodeWithText("App").assertExists()
    }
}
