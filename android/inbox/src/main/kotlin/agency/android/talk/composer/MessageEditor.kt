package agency.android.talk.composer

import agency.android.talk.voice.VoiceLanguage
import androidx.compose.ui.text.input.TextFieldValue

class MessageEditorLease internal constructor(val revision: Long, val cursor: Int)

/** One UI-dispatcher owner of the field, including its cursor and IME composition. */
class MessageEditor(initial: MessageComposition) {
    fun field(current: MessageComposition): TextFieldValue = TextFieldValue(current.draft)
    fun edit(value: TextFieldValue, onEdit: (String) -> Unit) = Unit
    fun lease(current: MessageComposition): MessageEditorLease? = null
    fun insert(lease: MessageEditorLease, current: MessageComposition, spoken: String,
        language: VoiceLanguage, onEdit: (String) -> Unit): Boolean = false
}
