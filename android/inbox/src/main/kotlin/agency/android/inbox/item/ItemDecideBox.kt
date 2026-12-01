package agency.android.inbox.item

import agency.android.client.inbox.RequestOption
import agency.android.client.text.*
import agency.android.inbox.InboxWords
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

@Composable
internal fun ItemDecideBox(item: RequestItem, draft: ItemDraft, canSend: Boolean, words: InboxWords,
    onChange: (ItemDraft) -> Unit, onRespond: (ItemResponse) -> Unit) {
    if (!item.isMine) {
        Text(words.text("card.othersLineUnnamed"), Modifier.padding(16.dp))
        return
    }
    OutlinedCard(Modifier.fillMaxWidth().testTag("decide-box"),
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant)) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            if (item.request.options.isNotEmpty()) ItemOptions(item, draft, words, onChange)
            ItemAnswerField(item, draft, words, onChange)
            ItemButtons(item, draft, canSend, words, onRespond)
        }
    }
}

@Composable
private fun ItemOptions(item: RequestItem, draft: ItemDraft, words: InboxWords, onChange: (ItemDraft) -> Unit) {
    Column(Modifier.selectableGroup(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(words.text("box.options"), style = MaterialTheme.typography.labelLarge)
        item.request.options.forEachIndexed { index, option ->
            ItemOption(option, index + 1, draft.choice == option.key, item.canAnswer, words) {
                onChange(draft.copy(choice = option.key))
            }
        }
    }
}

@Composable
private fun ItemOption(option: RequestOption, number: Int, selected: Boolean, enabled: Boolean,
    words: InboxWords, onPick: () -> Unit) {
    val colors = MaterialTheme.colorScheme
    Surface(contentColor = colors.onSurface, color = if (selected) colors.primaryContainer else colors.surface,
        shape = MaterialTheme.shapes.small, border = BorderStroke(1.dp, if (selected) colors.tertiary else colors.outlineVariant)) {
        Row(Modifier.fillMaxWidth().selectable(selected, enabled = enabled, role = Role.RadioButton, onClick = onPick)
            .testTag("option:${option.key}").padding(12.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Text(number.toString(), style = MaterialTheme.typography.labelLarge, color = colors.onSurfaceVariant)
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Text(shownLabel(option.text), fontWeight = FontWeight.Medium)
                if (option.isRecommended) Text(words.text("box.recommended"), style = MaterialTheme.typography.labelSmall)
                option.detail?.let { Text(shownText(it), style = MaterialTheme.typography.bodySmall, color = colors.onSurfaceVariant) }
            }
        }
    }
}

@Composable
private fun ItemAnswerField(item: RequestItem, draft: ItemDraft, words: InboxWords, onChange: (ItemDraft) -> Unit) {
    val label = when {
        item.request.options.isEmpty() -> words.text("paper.noteLabelOpen")
        item.request.kind == "question" -> words.text("box.replyLabel")
        else -> words.text("box.commentLabel", "from" to item.author)
    }
    Text(label, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
    OutlinedTextField(draft.text, { onChange(draft.copy(text = it)) }, enabled = item.canAnswer,
        modifier = Modifier.fillMaxWidth().testTag("answer-text").semantics { contentDescription = label }, minLines = 2)
}

@Composable
private fun ItemButtons(item: RequestItem, draft: ItemDraft, canSend: Boolean, words: InboxWords,
    onRespond: (ItemResponse) -> Unit) {
    val primary = item.response(draft)
    val comment = item.response(draft, commentOnly = true)
    val picked = item.request.options.firstOrNull { it.key == draft.choice }
    val verb = if (item.request.kind == "question") "reply" else "decide"
    val label = picked?.let { words.text("box.${verb}With", "option" to shownLabel(it.text)) } ?: words.text("box.$verb")
    Button(onClick = { if (canSend) primary?.let(onRespond) }, enabled = canSend && primary != null,
        modifier = Modifier.fillMaxWidth().testTag("decide"),
        colors = ButtonDefaults.buttonColors(containerColor = MaterialTheme.colorScheme.tertiary)) { Text(label) }
    if (item.request.kind != "question" && item.request.options.isNotEmpty()) {
        OutlinedButton(onClick = { if (canSend) comment?.let(onRespond) }, enabled = canSend && comment != null,
            modifier = Modifier.fillMaxWidth().testTag("comment")) { Text(words.text("box.comment")) }
        if (picked == null) Text(words.text("box.needOption"), style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}
