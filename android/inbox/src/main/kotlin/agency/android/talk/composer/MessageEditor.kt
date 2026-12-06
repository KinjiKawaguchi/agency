package agency.android.talk.composer

import agency.android.talk.voice.VoiceLanguage
import agency.android.talk.voice.spokenInto
import androidx.compose.runtime.*
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue

class MessageEditorLease internal constructor(internal val owner: Any, val revision: Long, val cursor: Int)

/** One UI-dispatcher owner of the field, including its cursor and IME composition. */
class MessageEditor(initial: MessageComposition) {
    private data class Binding(val scope: MessageScope, val session: String, val revision: Long, val text: String)
    private data class Field(val value: TextFieldValue, val revision: Long)
    private val owner = Any()
    private var binding = initial.binding()
    private var field by mutableStateOf(Field(TextFieldValue(initial.draft), 0))

    fun field(current: MessageComposition): TextFieldValue {
        synchronize(current)
        return field.value
    }

    fun edit(value: TextFieldValue, onEdit: (String) -> Unit) {
        if (value == field.value) return
        val changed = value.text != field.value.text
        field = Field(value, field.revision + 1)
        if (changed) onEdit(value.text)
    }

    fun lease(current: MessageComposition): MessageEditorLease? {
        synchronize(current)
        if (field.value.composition != null) return null
        return MessageEditorLease(owner, field.revision, field.value.selection.end)
    }

    fun insert(lease: MessageEditorLease, current: MessageComposition, spoken: String,
        language: VoiceLanguage, onEdit: (String) -> Unit): Boolean {
        if (lease.owner !== owner) return false
        synchronize(current)
        if (lease.revision != field.revision) return false
        val result = spokenInto(field.value.text, lease.cursor, spoken, language)
        val changed = result.text != field.value.text
        // Consume before notifying the draft owner, which may call back synchronously.
        field = Field(if (changed) TextFieldValue(result.text, TextRange(result.cursor)) else field.value,
            field.revision + 1)
        if (changed) onEdit(result.text)
        return changed
    }

    private fun synchronize(current: MessageComposition) {
        val next = current.binding()
        if (binding == next) return
        val sameEditor = binding.scope == next.scope && binding.session == next.session
        val value = if (sameEditor && field.value.text == next.text) field.value
            else TextFieldValue(next.text, TextRange(next.text.length))
        binding = next
        field = Field(value, field.revision + 1)
    }

    private fun MessageComposition.binding() = Binding(scope, session, revision, draft)
}
