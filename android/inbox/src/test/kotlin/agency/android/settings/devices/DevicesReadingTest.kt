package agency.android.settings.devices

import agency.android.client.node.Failure
import agency.android.client.node.NodeFailure
import agency.android.client.pairing.Device
import agency.android.client.pairing.DeviceList
import agency.android.client.pairing.OrgDevices
import agency.android.client.reading.Reading
import agency.android.inbox.InboxTheme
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
import kotlin.coroutines.EmptyCoroutineContext
import kotlinx.coroutines.asCoroutineDispatcher
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

private fun devicesOf(vararg ids: String) = DeviceList(listOf(OrgDevices("acme", ids.map { Device(it, "key-$it", it) })), emptyList())

private class Source(vararg script: () -> DeviceList) : () -> DeviceList {
    private val steps = script.toMutableList()
    val asked = java.util.concurrent.atomic.AtomicInteger()
    override fun invoke(): DeviceList { asked.incrementAndGet(); return (if (steps.size > 1) steps.removeAt(0) else steps.single())() }
}

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class DevicesReadingTest {
    @get:Rule val compose = createComposeRule()
    private var retry: () -> Unit = {}

    @Composable private fun Show(source: () -> DeviceList, reads: kotlin.coroutines.CoroutineContext = EmptyCoroutineContext) {
        val devices = rememberDevices(source, reads)
        Text(when (val reading = devices.reading) {
            Reading.Loading -> "loading"
            is Reading.Complete -> "whole:" + deviceCount(reading.value)
            is Reading.Partial -> "part"
            is Reading.Unreadable -> "failed"
        }, Modifier.testTag("reading"))
        retry = devices.retry
    }
    private fun lifecycleOwner() = object : LifecycleOwner {
        val registry = LifecycleRegistry(this).also { it.currentState = Lifecycle.State.RESUMED }
        override val lifecycle: Lifecycle get() = registry
    }
    private fun show(owner: LifecycleOwner, source: () -> () -> DeviceList, reads: kotlin.coroutines.CoroutineContext = EmptyCoroutineContext) = compose.setContent {
        CompositionLocalProvider(LocalLifecycleOwner provides owner) { InboxTheme { Show(source(), reads) } }
    }
    private fun assertReading(text: String) = compose.onNodeWithTag("reading").assertTextEquals(text)

    @Test fun theListIsReadWhenShownAndAgainWhenTheAppReturnsButNotWhileItIsAwayNorByPolling() {
        val source = Source({ devicesOf("a", "b") })
        val owner = lifecycleOwner()
        show(owner, { source })
        compose.waitForIdle()
        assertReading("whole:2")
        compose.mainClock.advanceTimeBy(600_000); compose.waitForIdle()
        assertEquals(1, source.asked.get())
        compose.runOnIdle { owner.registry.currentState = Lifecycle.State.CREATED }
        compose.mainClock.advanceTimeBy(600_000); compose.waitForIdle()
        assertEquals(1, source.asked.get())
        compose.runOnIdle { owner.registry.currentState = Lifecycle.State.RESUMED }
        compose.waitForIdle()
        assertEquals(2, source.asked.get())
    }

    @Test fun aFailureSaysItCouldNotBeReadAndARetryReadsAgain() {
        val source = Source({ throw NodeFailure(Failure.TRANSPORT) }, { devicesOf("a") })
        show(lifecycleOwner(), { source })
        compose.waitForIdle()
        assertReading("failed")
        compose.runOnIdle { retry() }
        compose.waitForIdle()
        assertReading("whole:1")
    }

    @Test fun anErrorThatIsNotTheNodesIsAlsoUnreadableAndDoesNotEndTheApp() {
        show(lifecycleOwner(), { Source({ throw IllegalStateException("socket closed") }) })
        compose.waitForIdle()
        assertReading("failed")
    }

    @Test fun aSignInEndStopsTheReadsForGoodAcrossTheBackgroundAndARetryStaysFailed() {
        val source = Source({ throw NodeFailure(Failure.NOT_ADMITTED) })
        val owner = lifecycleOwner()
        show(owner, { source })
        compose.waitForIdle()
        assertReading("failed")
        compose.runOnIdle { owner.registry.currentState = Lifecycle.State.CREATED }
        compose.runOnIdle { owner.registry.currentState = Lifecycle.State.RESUMED }
        compose.waitForIdle()
        compose.runOnIdle { retry() }
        compose.waitForIdle()
        assertReading("failed")
        assertEquals(1, source.asked.get())
    }

    @Test fun theAnswerOfAnotherSourceIsNeverShownWhileTheNewOnesReadIsStillPending() {
        val queue = java.util.concurrent.ConcurrentLinkedQueue<Runnable>()
        val reads = java.util.concurrent.Executor { queue.add(it) }.asCoroutineDispatcher()
        fun runAll() { while (true) (queue.poll() ?: return).run() }
        val old = Source({ devicesOf("a") })
        val fresh = Source({ devicesOf("a", "b", "c") })
        var current by mutableStateOf<() -> DeviceList>(old)
        show(lifecycleOwner(), { current }, reads)
        compose.waitForIdle(); runAll(); compose.waitForIdle()
        assertReading("whole:1")
        compose.runOnIdle { current = fresh }
        compose.waitForIdle()
        assertReading("loading")
        runAll(); compose.waitForIdle()
        assertReading("whole:3")
    }
}
