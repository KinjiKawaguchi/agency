package agency.android.talk.composer

import agency.android.talk.voice.SpokenField
import agency.android.talk.voice.SpokenLease
import agency.android.talk.voice.VoiceLanguage
import androidx.compose.ui.text.input.TextFieldValue

typealias MessageEditorLease = SpokenLease

/** One UI-dispatcher owner of the message field, including its cursor and IME composition. */
class MessageEditor(initial: MessageComposition) {
    private data class Place(val scope: MessageScope, val session: String)
    private val text = SpokenText(initial.spokenDraft())

    fun field(current: MessageComposition): TextFieldValue = text.field(current.spokenDraft())

    fun edit(value: TextFieldValue, onEdit: (String) -> Unit) = text.edit(value, onEdit)

    fun lease(current: MessageComposition): MessageEditorLease? = text.lease(current.spokenDraft())

    fun insert(lease: MessageEditorLease, current: MessageComposition, spoken: String,
        language: VoiceLanguage, onEdit: (String) -> Unit): Boolean = text.insert(lease, current.spokenDraft(), spoken, language, onEdit)

    /** The field as speech sees it, reading the host's [current] composition on each call. */
    fun spoken(current: () -> MessageComposition, onEdit: (String) -> Unit): SpokenField =
        text.spoken({ current().spokenDraft() }, onEdit)

    private fun MessageComposition.spokenDraft() = SpokenDraft(Place(scope, session), revision, draft)
}
