package agency.android.inbox.item

import agency.android.client.inbox.RequestOption
import agency.android.client.text.*
import agency.android.inbox.InboxWords
import agency.android.inbox.item.places.PageRecommendsNote
import agency.android.inbox.item.places.PageReport
import agency.android.inbox.item.places.PlacePicker
import agency.android.talk.composer.SpokenDraft
import agency.android.talk.composer.SpokenText
import agency.android.talk.voice.FieldVoice
import agency.android.talk.voice.LocalFieldVoice
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

/** The box to decide. [report] is what the drawn page told of itself: its places, for the place a comment is about, and the option it recommends, shown as the page's. */
@Composable
internal fun ItemDecideBox(item: RequestItem, draft: ItemDraft, canSend: Boolean, words: InboxWords,
    onChange: (ItemDraft) -> Unit, onRespond: (ItemResponse) -> Unit, report: PageReport = PageReport()) {
    if (!item.isMine) {
        Text(words.text("card.othersLineUnnamed"), Modifier.padding(16.dp))
        return
    }
    val text = remember(item.key) { SpokenText(draft.spokenDraft()) }
    val current by rememberUpdatedState(draft)
    val change by rememberUpdatedState(onChange)
    val spoken = remember(text) { text.spoken({ current.spokenDraft() }) { change(current.copy(text = it)) } }
    val voice = LocalFieldVoice.current(spoken)
    OutlinedCard(Modifier.fillMaxWidth().testTag("decide-box"),
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant)) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            if (item.request.options.isNotEmpty()) ItemOptions(item, draft, words, onChange, report.recommendedAmong(item.request.options))
            val places = report.places.orEmpty()
            if (places.isNotEmpty() || draft.place != null) PlacePicker(places, draft.place, item.canAnswer, words) { onChange(draft.copy(place = it)) }
            ItemAnswerField(item, draft, text, voice, words, onChange)
            // What is heard goes into the field; a press of send stops listening first, so that what is sent is what the member read.
            ItemButtons(item, draft, canSend, words) { voice?.stop(); onRespond(it) }
        }
    }
}

@Composable
private fun ItemOptions(item: RequestItem, draft: ItemDraft, words: InboxWords, onChange: (ItemDraft) -> Unit, pageRecommends: RequestOption?) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(words.text("box.options"), style = MaterialTheme.typography.labelLarge)
        pageRecommends?.let { PageRecommendsNote(item.author, it.text, words) }
        item.request.options.forEachIndexed { index, option ->
            ItemOption(option, index + 1, draft.choice == option.key, item.canAnswer, words, isPageRecommended = option.key == pageRecommends?.key) {
                onChange(draft.afterPress(option.key))
            }
        }
    }
}

@Composable
private fun ItemOption(option: RequestOption, number: Int, selected: Boolean, enabled: Boolean,
    words: InboxWords, isPageRecommended: Boolean, onPick: () -> Unit) {
    val colors = MaterialTheme.colorScheme
    Surface(contentColor = colors.onSurface, color = if (selected) colors.primaryContainer else colors.surface,
        shape = MaterialTheme.shapes.small, border = BorderStroke(1.dp, if (selected) colors.tertiary else colors.outlineVariant)) {
        Row(Modifier.fillMaxWidth().toggleable(selected, enabled = enabled, role = Role.Checkbox, onValueChange = { onPick() })
            .testTag("option:${option.key}").padding(12.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Text(number.toString(), style = MaterialTheme.typography.labelLarge, color = colors.onSurfaceVariant)
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Text(shownLabel(option.text), fontWeight = FontWeight.Medium)
                if (option.isRecommended) Text(words.text("box.recommended"), style = MaterialTheme.typography.labelSmall)
                if (isPageRecommended) Text(words.text("places.recommendsMark"), Modifier.testTag("page-recommends:${option.key}"), style = MaterialTheme.typography.labelSmall)
                option.detail?.let { Text(shownText(it), style = MaterialTheme.typography.bodySmall, color = colors.onSurfaceVariant) }
            }
        }
    }
}

/** The answer's words as the field holds them: one field per request, so that speech meant for one request never enters another's. */
private fun ItemDraft.spokenDraft() = SpokenDraft(key, 0, text)

@Composable
private fun ItemAnswerField(item: RequestItem, draft: ItemDraft, text: SpokenText, voice: FieldVoice?, words: InboxWords,
    onChange: (ItemDraft) -> Unit) {
    val label = when {
        item.request.options.isEmpty() -> words.text("paper.noteLabelOpen")
        item.request.kind == "question" -> words.text("box.replyLabel")
        else -> words.text("box.commentLabel", "from" to item.author)
    }
    val warning = commentLimitWarning(draft, words)
    Text(label, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.Bottom) {
        OutlinedTextField(text.field(draft.spokenDraft()), { value -> text.edit(value) { onChange(draft.copy(text = it)) } },
            enabled = item.canAnswer, modifier = Modifier.weight(1f).testTag("answer-text").semantics {
                contentDescription = label
                if (warning != null) error(warning)
            }, minLines = 2, maxLines = 6)
        voice?.Button(item.canAnswer)
    }
    voice?.Feedback()
    if (warning != null) CommentLimitWarning(warning)
}

@Composable
private fun ItemButtons(item: RequestItem, draft: ItemDraft, canSend: Boolean, words: InboxWords,
    onRespond: (ItemResponse) -> Unit) {
    val actions = ItemActions(item, draft, words)
    Button(onClick = { if (canSend) actions.primary?.let(onRespond) }, enabled = canSend && actions.primary != null,
        modifier = Modifier.fillMaxWidth().testTag("decide"),
        colors = ButtonDefaults.buttonColors(containerColor = MaterialTheme.colorScheme.tertiary)) { Text(actions.primaryLabel) }
    if (actions.hasComment) {
        OutlinedButton(onClick = { if (canSend) actions.comment?.let(onRespond) }, enabled = canSend && actions.comment != null,
            modifier = Modifier.fillMaxWidth().testTag("comment")) { Text(words.text("box.comment")) }
        if (actions.needsOption) Text(words.text("box.needOption"), style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}
