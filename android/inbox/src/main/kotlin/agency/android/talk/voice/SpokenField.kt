package agency.android.talk.voice

import androidx.compose.runtime.Composable
import androidx.compose.runtime.staticCompositionLocalOf

/**
 * A field's word for final speech: the field it was given by ([owner]), what the field writes for ([place]),
 * the field's revision and its cursor. Any change to the field's text, cursor, IME composition or place retires it.
 */
class SpokenLease internal constructor(internal val owner: Any, val place: Any, val revision: Long, val cursor: Int)

/** A field final speech may write into. It writes the field and nothing else: no signer, no transport, no send. */
interface SpokenField {
    /** The field as it is now, or `null` while the IME composes. */
    fun lease(): SpokenLease?
    /** Puts [spoken] at the lease's cursor when the field has not changed since; `true` when the text changed. */
    fun insert(lease: SpokenLease, spoken: String, language: VoiceLanguage): Boolean
}

/** The host's microphone for a field whose words the member reads and sends: the same control, service and settings as talk's. */
interface FieldVoice {
    @Composable fun Button(enabled: Boolean)
    /** What is heard and not yet final, a notice of what went wrong, and the voice settings when a press opens them. */
    @Composable fun Feedback()
    /** Stops at once: before the field's words are sent, so that what is sent is what the member read. */
    fun stop()
}

/** How a screen in this module asks its host for voice on a field: `null`, the default, offers no microphone. */
val LocalFieldVoice = staticCompositionLocalOf<@Composable (SpokenField) -> FieldVoice?> { { null } }
