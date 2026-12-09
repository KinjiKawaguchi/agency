package agency.android.settings.plugins

import agency.android.client.node.Failure
import agency.android.client.node.NodeFailure
import agency.android.client.organization.plugins.PluginEntry
import agency.android.client.organization.plugins.PluginListRead
import agency.android.client.organization.plugins.PluginSwitch
import agency.android.client.reading.Reading
import agency.android.inbox.InboxTheme
import agency.android.settings.ManualReads
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.LifecycleRegistry
import androidx.lifecycle.compose.LocalLifecycleOwner
import java.util.concurrent.atomic.AtomicInteger
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** The plugins as the settings hold them: read when shown and on return, a switch changes the list only by the node's answer, and one that may have taken effect makes the list unknown until it is read again. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class PluginsStateTest {
    @get:Rule val compose = createComposeRule()
    private var state: PluginsState? = null
    private fun entry(id: String, isOn: Boolean) = PluginEntry(id, "Plugin $id", "reads $id", isOn, emptyList(), true)
    private fun list(vararg entries: PluginEntry) = PluginListRead.Ready(entries.toList())

    private class Source(vararg answers: () -> PluginListRead) {
        private val script = answers.toMutableList()
        val asked = AtomicInteger()
        fun read(): PluginListRead { asked.incrementAndGet(); return (if (script.size > 1) script.removeAt(0) else script.single())() }
    }

    @Composable private fun Show(source: () -> PluginListRead, switcher: (String, Boolean) -> PluginSwitch, reads: kotlin.coroutines.CoroutineContext) {
        val plugins = rememberPlugins(source, switcher, reads)
        state = plugins
        val text = when (val reading = plugins.reading) {
            Reading.Loading -> "loading"
            is Reading.Complete -> (reading.value as? PluginListRead.Ready)?.plugins?.joinToString("|") { "${it.id}=${if (it.isOn) "on" else "off"}" } ?: "denied"
            is Reading.Partial, is Reading.Unreadable -> "failed"
        }
        Text(text, Modifier.testTag("list"))
        Text(plugins.pending.entries.joinToString("|") { "${it.key}->${it.value}" }, Modifier.testTag("pending"))
        Text(plugins.failed.entries.joinToString("|") { "${it.key}:${it.value}" }, Modifier.testTag("failed"))
    }
    private fun lifecycleOwner() = object : LifecycleOwner {
        val registry = LifecycleRegistry(this).also { it.currentState = Lifecycle.State.RESUMED }
        override val lifecycle: Lifecycle get() = registry
    }
    private fun show(owner: LifecycleOwner, source: () -> () -> PluginListRead, switcher: (String, Boolean) -> PluginSwitch, reads: kotlin.coroutines.CoroutineContext) = compose.setContent {
        CompositionLocalProvider(LocalLifecycleOwner provides owner) { InboxTheme { Show(source(), switcher, reads) } }
    }
    private fun assertList(text: String) = compose.onNodeWithTag("list").assertTextEquals(text)
    private fun assertPending(text: String) = compose.onNodeWithTag("pending").assertTextEquals(text)
    private fun assertFailed(text: String) = compose.onNodeWithTag("failed").assertTextEquals(text)
    private fun press(plugin: String, on: Boolean) = compose.runOnIdle { state!!.switch(plugin, on) }

    @Test fun theListIsReadWhenShownAndAgainWhenTheAppReturnsButNotWhileItIsAwayNorByPolling() {
        val source = Source({ list(entry("a", true)) })
        val owner = lifecycleOwner()
        show(owner, { source::read }, { _, _ -> PluginSwitch.NotKnown }, kotlin.coroutines.EmptyCoroutineContext)
        compose.waitForIdle()
        assertList("a=on")
        compose.mainClock.advanceTimeBy(600_000); compose.waitForIdle()
        assertEquals(1, source.asked.get())
        compose.runOnIdle { owner.registry.currentState = Lifecycle.State.CREATED }
        compose.mainClock.advanceTimeBy(600_000); compose.waitForIdle()
        assertEquals(1, source.asked.get())
        compose.runOnIdle { owner.registry.currentState = Lifecycle.State.RESUMED }
        compose.waitForIdle()
        assertEquals(2, source.asked.get())
    }

    @Test fun aSwitchThatIsOutChangesNothingUntilTheNodeAnswersAndThenOnlyThatPlugin() {
        val reads = ManualReads()
        val source = Source({ list(entry("a", true), entry("b", false)) })
        show(lifecycleOwner(), { source::read }, { plugin, on -> PluginSwitch.Done(entry(plugin, on)) }, reads.context)
        reads.runAll(); compose.waitForIdle()
        assertList("a=on|b=off")
        press("b", true)
        compose.waitForIdle()
        assertPending("b->true")
        assertList("a=on|b=off")
        reads.runAll(); compose.waitForIdle()
        assertList("a=on|b=on")
        assertPending("")
        assertFailed("")
        assertEquals("a switch is not a read of the list", 1, source.asked.get())
    }

    @Test fun aSwitchIsNotAskedTwiceWhileItIsOutNorOfAPluginTheListDoesNotHave() {
        val reads = ManualReads()
        val asked = AtomicInteger()
        show(lifecycleOwner(), { Source({ list(entry("a", true)) })::read }, { plugin, on -> asked.incrementAndGet(); PluginSwitch.Done(entry(plugin, on)) }, reads.context)
        reads.runAll(); compose.waitForIdle()
        press("a", false); press("a", false); press("nope", true)
        reads.runAll(); compose.waitForIdle()
        assertEquals(1, asked.get())
    }

    @Test fun aSwitchThatMayHaveTakenEffectMakesTheListUnknownUntilItIsReadAgainAndThenItIsWhatTheNodeSays() {
        val reads = ManualReads()
        val source = Source({ list(entry("a", true)) }, { list(entry("a", false)) })
        show(lifecycleOwner(), { source::read }, { _, _ -> PluginSwitch.NotKnown }, reads.context)
        reads.runAll(); compose.waitForIdle()
        assertList("a=on")
        press("a", false)
        repeat(3) { compose.waitForIdle(); reads.runAll() }
        compose.waitForIdle()
        assertList("a=off")
        assertEquals(2, source.asked.get())
        assertFailed("a:COULD_NOT_ANSWER")
    }

    @Test fun whileTheListIsReadAgainNothingIsKnownOfAnyPlugin() {
        val reads = ManualReads()
        val source = Source({ list(entry("a", true)) }, { list(entry("a", false)) })
        show(lifecycleOwner(), { source::read }, { _, _ -> PluginSwitch.NotKnown }, reads.context)
        reads.runAll(); compose.waitForIdle()
        press("a", false)
        compose.waitForIdle()
        reads.runAll(); compose.waitForIdle()
        assertList("loading")
        assertTrue("a switch is not asked of a list that is not known", state!!.reading == Reading.Loading)
        press("a", true)
        compose.waitForIdle()
        assertPending("")
    }

    @Test fun aRefusalKeepsTheLineAndASignInEndStopsTheReadsForGood() {
        val reads = ManualReads()
        val source = Source({ list(entry("a", true)) })
        val owner = lifecycleOwner()
        var answer: PluginSwitch = PluginSwitch.Refused(409, "no")
        show(owner, { source::read }, { _, _ -> answer }, reads.context)
        reads.runAll(); compose.waitForIdle()
        press("a", false); reads.runAll(); compose.waitForIdle()
        assertList("a=on"); assertFailed("a:REFUSED")
        answer = PluginSwitch.Failed(Failure.NOT_ADMITTED)
        press("a", false); reads.runAll(); compose.waitForIdle()
        assertFailed("a:REFUSED")
        compose.runOnIdle { owner.registry.currentState = Lifecycle.State.CREATED }
        compose.runOnIdle { owner.registry.currentState = Lifecycle.State.RESUMED }
        reads.runAll(); compose.waitForIdle()
        compose.runOnIdle { state!!.retry() }
        reads.runAll(); compose.waitForIdle()
        assertEquals("nothing is asked after the sign-in ended", 1, source.asked.get())
        press("a", false); reads.runAll(); compose.waitForIdle()
        assertPending("")
    }

    @Test fun aFailureOfTheListSaysSoAndARetryReadsAgain() {
        val reads = ManualReads()
        val source = Source({ throw NodeFailure(Failure.TRANSPORT) }, { list(entry("a", true)) })
        show(lifecycleOwner(), { source::read }, { _, _ -> PluginSwitch.NotKnown }, reads.context)
        reads.runAll(); compose.waitForIdle()
        assertList("failed")
        compose.runOnIdle { state!!.retry() }
        compose.waitForIdle()
        assertList("loading")
        reads.runAll(); compose.waitForIdle()
        assertList("a=on")
    }

    @Test fun aNodeThatHasNoneToGiveIsDeniedAndAskedOfNothing() {
        val reads = ManualReads()
        val asked = AtomicInteger()
        show(lifecycleOwner(), { Source({ PluginListRead.Denied })::read }, { _, _ -> asked.incrementAndGet(); PluginSwitch.NotKnown }, reads.context)
        reads.runAll(); compose.waitForIdle()
        assertList("denied")
        press("a", true)
        reads.runAll(); compose.waitForIdle()
        assertEquals(0, asked.get())
    }

    @Test fun anotherSourceStartsAnewAndTheAnswerOfASwitchOfTheOldOneIsNeverShown() {
        val reads = ManualReads()
        var which by mutableStateOf(0)
        val old = Source({ list(entry("a", true)) })
        val fresh = Source({ list(entry("z", true)) })
        val oldRead = old::read
        val freshRead = fresh::read
        show(lifecycleOwner(), { if (which == 0) oldRead else freshRead }, { plugin, on -> PluginSwitch.Done(entry(plugin, on)) }, reads.context)
        reads.runAll(); compose.waitForIdle()
        assertList("a=on")
        press("a", false)
        compose.waitForIdle()
        compose.runOnIdle { which = 1 }
        compose.waitForIdle()
        assertList("loading")
        reads.runAll(); compose.waitForIdle()
        assertList("z=on")
        assertPending("")
    }
}
