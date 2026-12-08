package agency.android.organization.state

import kotlin.coroutines.EmptyCoroutineContext
import agency.android.client.organization.*
import agency.android.client.organization.state.*
import agency.android.client.reading.Reading
import agency.android.inbox.InboxTheme
import agency.android.organization.*
import androidx.activity.OnBackPressedDispatcher
import androidx.activity.compose.LocalOnBackPressedDispatcherOwner
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class UnitPageBackTest {
    @get:Rule val compose = createComposeRule()
    @Test fun androidBackReturnsFromThePageToTheTree() {
        lateinit var back: OnBackPressedDispatcher
        val source = object : UnitStates {
            override fun waiting(org: String, team: String) = agency.android.client.organization.state.UnitRead.Denied
            override fun people(org: String, team: String, viewer: String?) = agency.android.client.organization.state.UnitRead.Denied
            override fun agents(org: String, team: String) = UnitRead.Denied
            override fun activity(org: String, team: String, since: String) = UnitRead.Denied
        }
        val tree = Reading.Complete(listOf(OrganizationBranch(OrganizationRef("acme", "Acme"),
            Reading.Complete(ChartRead.Ready(chart())))))
        compose.setContent {
            back = LocalOnBackPressedDispatcherOwner.current!!.onBackPressedDispatcher
            InboxTheme { OrganizationBrowser(tree, {}, UnitPageReads(source), EmptyCoroutineContext) }
        }
        compose.onNodeWithText("App").performClick()
        compose.onNodeWithTag("unit-page").assertExists()
        compose.runOnIdle { back.onBackPressed() }
        compose.onNodeWithTag("unit-page").assertDoesNotExist()
        compose.onNodeWithTag("org-tree").assertExists()
    }
}
