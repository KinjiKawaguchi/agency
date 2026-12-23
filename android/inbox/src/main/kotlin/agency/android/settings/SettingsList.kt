package agency.android.settings

import agency.android.client.reading.Reading
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.text.font.FontWeight

/** The groups, one line a row: its name at the start, what it says of itself at the end. A group with no row is left out. The row whose page stands beside the list is [selected]. */
@Composable
internal fun SettingsList(sections: List<SettingsSection>, words: SettingsWords, enabled: Boolean, onOpen: (String) -> Unit,
    modifier: Modifier = Modifier, selected: String? = null) {
    // Beside a page the rows reach further out than their text, so a marked row has room on both sides of it.
    val inset = if (selected == null) 4.dp else 16.dp
    Column(modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 24.dp - inset, vertical = 20.dp)) {
        sections.filter { it.rows.isNotEmpty() }.forEach { section ->
            SettingsGroupBlock(section, words, enabled, selected, inset, onOpen)
        }
    }
}

@Composable
private fun SettingsGroupBlock(section: SettingsSection, words: SettingsWords, enabled: Boolean, selected: String?, inset: Dp,
    onOpen: (String) -> Unit) {
    Text(words.group(section.group), fontSize = 13.sp, fontWeight = FontWeight.Normal,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        modifier = Modifier.padding(start = inset, bottom = 6.dp).semantics { heading() })
    HorizontalDivider()
    section.rows.forEach { row ->
        SettingsRowLine(row, words, enabled, row.id == selected, inset) { onOpen(row.id) }
        HorizontalDivider()
    }
    Spacer(Modifier.height(16.dp))
}

@Composable
private fun SettingsRowLine(row: SettingsRow, words: SettingsWords, enabled: Boolean, isSelected: Boolean, inset: Dp, onOpen: () -> Unit) {
    val mark = if (isSelected) Modifier.background(MaterialTheme.colorScheme.primaryContainer, MaterialTheme.shapes.extraSmall)
        .semantics { this.selected = true } else Modifier
    Row(Modifier.fillMaxWidth().heightIn(min = 52.dp).testTag("settings-row-${row.id}").then(mark)
        .clickable(enabled, role = Role.Button, onClick = onOpen)
        .padding(start = inset, end = 16.dp, top = 10.dp, bottom = 10.dp), verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        Text(row.title, Modifier.weight(1f))
        row.value?.let { SettingsReadText(it, words, "settings-value-loading-${row.id}") }
    }
}

/** What a [Reading] of text says where its value goes: the text if it is whole, a bar while it is read, and that it could not be read for any other case. */
@Composable
internal fun SettingsReadText(value: Reading<String, Nothing>, words: SettingsWords, loadingTag: String) {
    when (value) {
        is Reading.Complete -> ValueText(value.value)
        Reading.Loading -> Box(Modifier.testTag(loadingTag).width(88.dp).height(14.dp)
            .background(MaterialTheme.colorScheme.onSurface.copy(alpha = .12f), RoundedCornerShape(4.dp)))
        is Reading.Partial, is Reading.Unreadable -> ValueText(words.text("values.unreadable"))
    }
}

@Composable
private fun ValueText(text: String) =
    Text(text, color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)
