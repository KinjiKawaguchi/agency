package agency.android.organization.plugins

import agency.android.client.node.Failure
import agency.android.client.organization.plugins.*
import agency.android.inbox.InboxTheme
import agency.android.organization.OrganizationWords
import agency.android.organization.member.memberChart
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.LifecycleRegistry
import androidx.lifecycle.compose.LocalLifecycleOwner
import kotlin.coroutines.EmptyCoroutineContext
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** When a unit's plugin panels are asked for: when its 状態 tab is shown and every 30 seconds while it is, in the language of the screen. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class PluginsReadingTest {
    @get:Rule val compose = createComposeRule()
    private val chart = memberChart()

    private class Source(var answer: () -> PluginsRead) : UnitPlugins {
        val asked = java.util.Collections.synchronizedList(mutableListOf<String>())
        override fun read(org: String, unit: String, lang: String): PluginsRead { asked += "$org/$unit/$lang"; return answer() }
    }

    private fun ready(label: String) = PluginsRead.Ready(UnitPanels("acme", "App", listOf(
        PluginPanel("maintenance", label, "alerts", "App", 3600, PanelState.OK, emptyList(), emptyList()))))

    /** The reading is made inside the lifecycle `owner` gives, so that what its stages do to the reads is what the test moves. */
    private fun show(source: Source?, selected: () -> Boolean = { true }, owner: LifecycleOwner? = null) = compose.setContent {
        val content = @androidx.compose.runtime.Composable {
            val reading = rememberPluginsReading(source, "acme", "App", "ja", selected(), EmptyCoroutineContext)
            InboxTheme { PluginPanels(chart, "App", reading, OrganizationWords.forLanguage("en")) }
        }
        if (owner == null) content() else CompositionLocalProvider(LocalLifecycleOwner provides owner) { content() }
    }

    @Test fun thePanelsAreAskedForOnOpenWithTheLanguageOfTheScreenAndThenEveryThirtySeconds() {
        val source = Source { ready("Maintenance") }
        show(source)
        compose.waitForIdle()
        compose.onNodeWithText("Maintenance").assertExists()
        assertEquals(listOf("acme/App/ja"), source.asked)
        compose.mainClock.advanceTimeBy(31_000)
        compose.waitForIdle()
        assertEquals(2, source.asked.size)
    }

    @Test fun aTabThatIsNotShownIsNotAsked() {
        val source = Source { ready("Maintenance") }
        show(source, selected = { false })
        compose.waitForIdle()
        compose.mainClock.advanceTimeBy(65_000)
        assertEquals(emptyList<String>(), source.asked)
        compose.onNodeWithTag("plugin-panels").assertDoesNotExist()
    }

    @Test fun aRefusalEndsTheReadsAndTheSection() {
        val source = Source { PluginsRead.Denied }
        show(source)
        compose.waitForIdle()
        compose.mainClock.advanceTimeBy(65_000)
        compose.waitForIdle()
        assertEquals(1, source.asked.size)
        compose.onNodeWithTag("plugin-panels").assertDoesNotExist()
    }

    @Test fun anAnswerThatCannotBeRefreshedIsReplacedByTheFailureAndAskedAgain() {
        var calls = 0
        val source = Source { if (++calls == 2) PluginsRead.Failed(Failure.TRANSPORT) else ready("Maintenance") }
        show(source)
        compose.waitForIdle()
        compose.onNodeWithText("Maintenance").assertExists()
        compose.mainClock.advanceTimeBy(31_000)
        compose.waitForIdle()
        compose.onNodeWithTag("plugins-unread").assertExists()
        compose.onAllNodesWithText("Maintenance").assertCountEquals(0)
        compose.mainClock.advanceTimeBy(31_000)
        compose.waitForIdle()
        compose.onNodeWithText("Maintenance").assertExists()
    }

    @Test fun aSignInEndStopsTheReadsForGoodAlsoWhenThePageGoesToTheBackgroundAndComesBack() {
        val owner = object : LifecycleOwner {
            val registry = LifecycleRegistry(this)
            override val lifecycle: Lifecycle get() = registry
        }
        owner.registry.currentState = Lifecycle.State.RESUMED
        val source = Source { PluginsRead.Failed(Failure.NOT_ADMITTED) }
        show(source, owner = owner)
        compose.waitForIdle()
        assertEquals(1, source.asked.size)
        compose.runOnIdle { owner.registry.currentState = Lifecycle.State.CREATED }
        compose.waitForIdle()
        compose.runOnIdle { owner.registry.currentState = Lifecycle.State.RESUMED }
        compose.waitForIdle()
        compose.mainClock.advanceTimeBy(31_000)
        compose.waitForIdle()
        assertEquals(1, source.asked.size)
    }

    @Test fun thePanelsAreAskedForAgainWhenTheTabIsShownAgain() {
        var selected by mutableStateOf(true)
        val source = Source { ready("Maintenance") }
        show(source, selected = { selected })
        compose.waitForIdle()
        compose.runOnIdle { selected = false }
        compose.waitForIdle()
        compose.mainClock.advanceTimeBy(65_000)
        assertEquals(1, source.asked.size)
        compose.runOnIdle { selected = true }
        compose.waitForIdle()
        assertEquals(2, source.asked.size)
    }

    @Test fun aPageWithNoSourceAsksNothingAndShowsNothing() {
        show(null)
        compose.waitForIdle()
        compose.onNodeWithTag("plugin-panels").assertDoesNotExist()
        compose.onNodeWithTag("plugins-unread").assertDoesNotExist()
    }
}
