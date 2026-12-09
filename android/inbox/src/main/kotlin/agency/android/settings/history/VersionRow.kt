package agency.android.settings.history

import agency.android.client.organization.history.HistoryEntry
import agency.android.client.organization.history.SignatureCheck
import agency.android.settings.SettingsWords
import agency.android.settings.members.relativeTime
import androidx.compose.foundation.layout.*
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import java.time.Instant

/**
 * One version of the org as the node says it: when it was signed and by which key (as the node names it, beside a valid signature only), what the signature showed, whether it follows the one before,
 * and its changes. The verdict is the node's word and nothing more: no version reads as valid unless the node said so, one the node does not keep says so, and a fork is drawn whatever the
 * signature is. An absent `follows` says nothing. Every text is plain.
 */
@Composable
internal fun VersionRow(entry: HistoryEntry, words: SettingsWords, now: Instant) {
    val locale = LocalConfiguration.current.locales[0]
    val muted = MaterialTheme.colorScheme.onSurfaceVariant
    Column(Modifier.fillMaxWidth().testTag("version-${entry.version}"), verticalArrangement = Arrangement.spacedBy(2.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(words.text("history.version", "number" to entry.version), fontWeight = FontWeight.Bold)
            entry.at?.takeIf { entry.isKept }?.let { Text(words.text("history.signed", "when" to relativeTime(it, now, locale, words)), color = muted) }
        }
        entry.signedBy?.takeIf { entry.isKept && entry.signature == SignatureCheck.VALID }?.let {
            Text(words.text("history.signedBy", "key" to it), color = muted, style = MaterialTheme.typography.bodyMedium)
        }
        if (!entry.isKept) {
            Text(words.text("history.notKept"), color = muted, style = MaterialTheme.typography.bodyMedium)
            return@Column
        }
        entry.signature?.let { Text(words.text("history.signatures.${it.word}"), Modifier.testTag("signature-${entry.version}"),
            color = if (it == SignatureCheck.INVALID) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurface, style = MaterialTheme.typography.bodyMedium) }
        if (entry.follows == false) Text(words.text("history.fork"), Modifier.testTag("fork-${entry.version}"), color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodyMedium)
        entry.comparedWith?.let { Text(words.text("history.comparedWith", "number" to it), color = muted, style = MaterialTheme.typography.bodyMedium) }
        if (entry.changes.isEmpty()) Text(words.text("history.noChanges"), color = muted, style = MaterialTheme.typography.bodyMedium)
        entry.changes.forEach { Text("• $it", style = MaterialTheme.typography.bodyMedium) }
    }
}

private val SignatureCheck.word get() = when (this) {
    SignatureCheck.VALID -> "valid"; SignatureCheck.INVALID -> "invalid"; SignatureCheck.NOT_CHECKED -> "notChecked"
}
