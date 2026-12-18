package agency.android.talk.composer

import agency.android.talk.voice.SpokenField
import agency.android.talk.voice.SpokenLease
import agency.android.talk.voice.VoiceLanguage
import agency.android.talk.voice.spokenInto
import androidx.compose.runtime.*
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue

/**
 * What the host holds of a field: what it writes for ([place]), the host's revision of the text, and the text.
 * A different place is a different field: its cursor starts again at the end.
 */
data class SpokenDraft(val place: Any, val revision: Long, val text: String)

/** One UI-dispatcher owner of a field's text, cursor and IME composition, for typing and final speech alike. */
class SpokenText(initial: SpokenDraft) {
    private data class Field(val value: TextFieldValue, val revision: Long)
    private val owner = Any()
    private var binding = initial
    private var field by mutableStateOf(Field(TextFieldValue(initial.text), 0))

    fun field(current: SpokenDraft): TextFieldValue {
        synchronize(current)
        return field.value
    }

    fun edit(value: TextFieldValue, onEdit: (String) -> Unit) {
        if (value == field.value) return
        val changed = value.text != field.value.text
        field = Field(value, field.revision + 1)
        if (changed) onEdit(value.text)
    }

    fun lease(current: SpokenDraft): SpokenLease? {
        synchronize(current)
        if (field.value.composition != null) return null
        return SpokenLease(owner, current.place, field.revision, field.value.selection.end)
    }

    fun insert(lease: SpokenLease, current: SpokenDraft, spoken: String, language: VoiceLanguage, onEdit: (String) -> Unit): Boolean {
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

    /** This field as speech sees it; [current] and [onEdit] are read on each call, on the UI dispatcher. */
    fun spoken(current: () -> SpokenDraft, onEdit: (String) -> Unit): SpokenField = object : SpokenField {
        override fun lease(): SpokenLease? = this@SpokenText.lease(current())
        override fun insert(lease: SpokenLease, spoken: String, language: VoiceLanguage): Boolean =
            this@SpokenText.insert(lease, current(), spoken, language, onEdit)
    }

    private fun synchronize(current: SpokenDraft) {
        if (binding == current) return
        val sameField = binding.place == current.place
        val value = if (sameField && field.value.text == current.text) field.value
            else TextFieldValue(current.text, TextRange(current.text.length))
        binding = current
        field = Field(value, field.revision + 1)
    }
}
