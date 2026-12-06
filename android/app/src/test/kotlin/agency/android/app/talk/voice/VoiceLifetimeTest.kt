package agency.android.app.talk.voice

import androidx.lifecycle.*
import agency.android.talk.voice.VoiceMode
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** Criteria for #1857: lifecycle callbacks stop recognition before a later UI frame. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = android.app.Application::class)
class VoiceLifetimeTest {
    private class Owner : LifecycleOwner {
        override val lifecycle = LifecycleRegistry.createUnsafe(this).apply { currentState = Lifecycle.State.RESUMED }
    }

    @Test fun `pause cancels immediately and resume does not restart`() {
        val f = InputFixture(); f.mode = VoiceMode.LOCAL
        val owner = Owner()
        val lifetime = VoiceLifetime(f.input, owner.lifecycle) { {} }
        f.input.press(); val session = f.sessions.single()
        owner.lifecycle.handleLifecycleEvent(Lifecycle.Event.ON_PAUSE)
        session.listener.onResults(answer("after pause"))
        assertEquals(1, session.closes); assertTrue(f.writes.isEmpty())
        owner.lifecycle.handleLifecycleEvent(Lifecycle.Event.ON_RESUME)
        assertEquals(1, f.sessions.size); assertFalse(f.input.captureState.value.listening)
        lifetime.close()
    }

    @Test fun `disconnect stops immediately and composition disposal unregisters the observer`() {
        val f = InputFixture(); f.mode = VoiceMode.LOCAL
        var disconnect: () -> Unit = {}
        var removed = 0
        val owner = Owner()
        val lifetime = VoiceLifetime(f.input, owner.lifecycle) { stop -> disconnect = stop; { removed++ } }
        f.input.press(); val session = f.sessions.single()
        disconnect()
        session.listener.onResults(answer("after disconnect")); f.input.press()
        assertEquals(1, session.closes); assertEquals(1, f.sessions.size); assertTrue(f.writes.isEmpty())
        lifetime.close(); lifetime.close()
        assertEquals(1, removed); assertEquals(0, owner.lifecycle.observerCount)
    }

    @Test fun `leaving the composition cancels before a service cleanup callback can edit`() {
        val f = InputFixture(); f.mode = VoiceMode.LOCAL
        val owner = Owner()
        val lifetime = VoiceLifetime(f.input, owner.lifecycle) { {} }
        f.input.press(); val session = f.sessions.single()
        session.onClose = { session.listener.onResults(answer("from cleanup")) }
        lifetime.close()
        assertEquals(1, session.closes); assertTrue(f.writes.isEmpty())
        assertEquals(0, owner.lifecycle.observerCount)
    }
}
