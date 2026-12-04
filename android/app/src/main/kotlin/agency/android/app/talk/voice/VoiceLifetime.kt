package agency.android.app.talk.voice

import androidx.lifecycle.Lifecycle

internal class VoiceLifetime(input: VoiceInput, lifecycle: Lifecycle,
    subscribe: (() -> Unit) -> (() -> Unit),
) : AutoCloseable {
    override fun close() = Unit
}
