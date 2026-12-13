package agency.android.app.talk.host

import agency.android.app.talk.outbox.MessagePhase
import agency.android.client.reading.Reading
import agency.android.client.talk.*
import agency.android.talk.TalkWords
import agency.android.talk.composer.*
import agency.android.talk.conversation.ConversationWriting
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.unit.dp

@Composable
internal fun hostMessageWriting(host: HostMessages, conversation: Conversation, agent: TalkableAgent?,
    interactive: Boolean, onRead: () -> Unit, onAdd: () -> Unit, visible: () -> Boolean = { interactive },
    onNavigation: (() -> Unit) -> (() -> Unit) = { {} },
): ConversationWriting {
    val language = LocalConfiguration.current.locales[0].language
    val words = TalkWords.forLanguage(language)
    val kept by host.state.collectAsState()
    val taken by host.taken.collectAsState()
    val editor = remember(host, conversation.key) { host.editor(conversation.key, conversation.label) }
    val draft by editor.state.collectAsState()
    val field = remember(editor) { MessageEditor(editor.state.value.composition) }
    val voice = rememberHostVoice(host, editor, field, visible, onNavigation)
    val entries = (kept as? Reading.Complete)?.value?.filter { it.content().key == conversation.key }
    val takenHere = taken.filter { it.content().key == conversation.key }
    // Kept here or taken by the node and not yet read back: in the order they were written, which is where they stay until the node's own copy takes their place.
    val rows = (entries.orEmpty() + takenHere).map { entry ->
        val content = entry.content()
        ConversationEntry(content.id, content.at, "message", content.text)
    }.sortedBy { it.at } // Local rows are additional; an unreadable store has its own visible state below.
    return ConversationWriting(rows, host::observed, row = { row ->
        val local = entries?.singleOrNull { it.content().id == row.id }
        // A message the node accepted stands as one waiting to be sent does: on its way, until its own copy is read.
        val phase = local?.phase ?: MessagePhase.QUEUED.takeIf { takenHere.any { it.content().id == row.id } }
        MessageRowStatus(row, conversation, words, phase?.name, onRead,
            onSendAgain = {
                if (interactive) when (local?.phase) {
                    MessagePhase.STOPPED -> host.retry(local.document)
                    MessagePhase.UNEXPECTED, MessagePhase.REFUSED -> host.writeAgain(local.document)
                    else -> row.text?.let(editor::edit)
                }
            }, onDiscard = { if (interactive && local != null) host.discard(local.document) })
    }, composer = {
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            val composition = draft.composition.let { if (interactive) it else it.copy(readiness = MessageReadiness.READING) }
            MessageComposer(composition, editor::edit, {
                val send = { if (interactive) host.submit(conversation.key) }
                if (voice != null) voice.input.submit(send) else send()
            }, fieldEditor = field, voiceControl = { voice?.Button(interactive) },
                custodyNote = custodyNote(agent, composition.readiness, words, language), onAdd = onAdd,
                draftSaveFailed = draft.saveFailed, draftUnreadable = draft.unreadable,
                signInNotice = words.text("host.signIn").takeIf { entries?.any { it.phase == MessagePhase.SIGN_IN } == true })
            voice?.Feedback()
            if (kept is Reading.Unreadable)
                TextButton(onClick = onRead, enabled = interactive) { Text(words.text("retry")) }
        }
    }, showEmpty = kept is Reading.Complete)
}

private fun custodyNote(agent: TalkableAgent?, readiness: MessageReadiness, words: TalkWords, language: String): String? {
    if (readiness != MessageReadiness.READY) return null
    val takes = agent?.takesCustody ?: return null
    if ("hardware" in takes) return null
    if (takes.isEmpty()) return words.text("composer.custodyOff")
    val names = listOf("hardware", "browser", "file").filter { it in takes }
    if (names.isEmpty()) return null
    return words.text("composer.custodyTakes", "taken" to names.joinToString(if (language == "ja") "または" else " or ") {
        words.text("composer.custodyNames.$it")
    }, "own" to words.text("composer.custodyNames.hardware"))
}
