package agency.android.app.talk.voice

import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver

/** Stop synchronously on lifecycle events; a render is not an authorization boundary. */
internal class VoiceLifetime(private val input: VoiceInput, private val lifecycle: Lifecycle,
    subscribe: (() -> Unit) -> (() -> Unit),
) : AutoCloseable {
    private var closed = false
    private val observer = LifecycleEventObserver { _, event ->
        when (event) {
            Lifecycle.Event.ON_DESTROY -> input.close()
            Lifecycle.Event.ON_PAUSE, Lifecycle.Event.ON_STOP -> input.stop()
            else -> Unit
        }
    }
    private val unsubscribe = subscribe(input::close)
    init {
        lifecycle.addObserver(observer)
        if (!lifecycle.currentState.isAtLeast(Lifecycle.State.RESUMED)) input.stop()
    }
    override fun close() {
        if (closed) return
        closed = true
        input.close()
        lifecycle.removeObserver(observer)
        unsubscribe()
    }
}
