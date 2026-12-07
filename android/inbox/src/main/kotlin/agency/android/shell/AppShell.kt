package agency.android.shell

import agency.android.inbox.R
import agency.android.talk.TalkWords
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

enum class AppEntry(val word: String, val icon: Int) {
    INBOX("nav.inbox", R.drawable.shell_inbox), TALK("nav.talk", R.drawable.talk_chat),
    ORGANIZATION("nav.organization", R.drawable.shell_org), SETTINGS("nav.settings", R.drawable.shell_settings),
}

/** The same four destinations form a bottom bar below 720 dp and a rail beside wider content. */
@Composable
fun AppShell(selected: AppEntry, entries: List<AppEntry>, enabled: Boolean, onSelect: (AppEntry) -> Unit,
    modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    val words = TalkWords.forLanguage(LocalConfiguration.current.locales[0].language)
    Surface(modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
        BoxWithConstraints {
            if (maxWidth < 720.dp) Column {
                Box(Modifier.weight(1f).fillMaxWidth()) { content() }
                HorizontalDivider()
                Row(Modifier.fillMaxWidth().testTag("shell-bar").semantics { contentDescription = words.text("nav.label") }) {
                    entries.forEach { entry -> ShellEntry(entry, selected, words, enabled, false, onSelect, Modifier.weight(1f)) }
                }
            } else Row {
                Column(Modifier.width(IntrinsicSize.Max).fillMaxHeight().padding(8.dp).testTag("shell-rail")
                    .semantics { contentDescription = words.text("nav.label") }, verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    entries.forEach { entry -> ShellEntry(entry, selected, words, enabled, true, onSelect, Modifier.fillMaxWidth()) }
                }
                VerticalDivider()
                Box(Modifier.weight(1f).fillMaxHeight()) { content() }
            }
        }
    }
}

@Composable
private fun ShellEntry(entry: AppEntry, selected: AppEntry, words: TalkWords, enabled: Boolean, wide: Boolean,
    onSelect: (AppEntry) -> Unit, modifier: Modifier) {
    val active = selected == entry
    val ink = if (active) MaterialTheme.colorScheme.onSurface else MaterialTheme.colorScheme.onSurfaceVariant
    val shape = if (wide) RoundedCornerShape(50) else RoundedCornerShape(0)
    val fill = if (wide && active) MaterialTheme.colorScheme.secondaryContainer else MaterialTheme.colorScheme.background
    Box(modifier.clip(shape).background(fill).selectable(active, enabled = enabled, role = Role.Tab,
        onClick = { onSelect(entry) }).heightIn(min = if (wide) 44.dp else 56.dp), contentAlignment = if (wide) Alignment.CenterStart else Alignment.Center) {
        if (active && !wide) Box(Modifier.fillMaxWidth().height(2.dp).background(ink).align(Alignment.TopCenter))
        if (wide) Row(Modifier.padding(horizontal = 12.dp), verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Icon(painterResource(entry.icon), null, Modifier.size(20.dp), tint = ink)
            Text(words.text(entry.word), color = ink, fontSize = 14.sp, maxLines = 1)
        } else Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Icon(painterResource(entry.icon), null, Modifier.size(20.dp), tint = ink)
            Text(words.text(entry.word), color = ink, fontSize = 11.sp, maxLines = 1)
        }
    }
}
