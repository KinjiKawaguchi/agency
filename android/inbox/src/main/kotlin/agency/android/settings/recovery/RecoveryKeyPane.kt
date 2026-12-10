package agency.android.settings.recovery

import agency.android.client.organization.recovery.OrgRecoveryKey
import agency.android.client.organization.recovery.RecoveryKeyState
import agency.android.client.organization.recovery.worstOf
import agency.android.client.organization.state.wireInstant
import agency.android.settings.SettingsWords
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale

/** What the row says at its end for the orgs' keys: the worst of them (the web's words); none when no org holds one. */
fun recoveryKeyValue(keys: List<OrgRecoveryKey>, words: SettingsWords): String? = worstOf(keys)?.let { words.text(valueKey(it)) }

private fun valueKey(state: RecoveryKeyState) = when (state) {
    RecoveryKeyState.MADE -> "values.keyMade"
    RecoveryKeyState.NOT_MADE -> "values.keyNotMade"
    RecoveryKeyState.NOT_KNOWN -> "values.keyNotKnown"
}

/** What the node says of one org's key as a sentence: when it was made, when the node said it and the time is one; that it is not made; or that the node did not say. */
fun recoveryKeySentence(key: OrgRecoveryKey, words: SettingsWords, locale: Locale, zone: ZoneId = ZoneId.systemDefault()): String = when (key.state) {
    RecoveryKeyState.MADE -> {
        val day = key.madeAt?.let(::wireInstant)?.let { dayWithYear(it, locale, zone) }
        if (day == null) words.text("recoveryKey.made", "org" to key.label) else words.text("recoveryKey.madeOn", "org" to key.label, "date" to day)
    }
    RecoveryKeyState.NOT_MADE -> words.text("recoveryKey.notMade", "org" to key.label)
    RecoveryKeyState.NOT_KNOWN -> words.text("recoveryKey.notKnown", "org" to key.label)
}

/** A day with its year, as the web says it: `2026年12月3日` in Japanese, `Dec 3, 2026` otherwise. */
internal fun dayWithYear(at: java.time.Instant, locale: Locale, zone: ZoneId): String =
    DateTimeFormatter.ofPattern(if (locale.language == "ja") "yyyy年M月d日" else "MMM d, yyyy", locale).withZone(zone).format(at)

/**
 * What the node says of each org's recovery key, and the way to make or replace it: one block for each org whose root key the node holds, then, once, where the recovery words appear. No button
 * makes the key, and its words are never here.
 */
@Composable
fun RecoveryKeyPane(keys: List<OrgRecoveryKey>, words: SettingsWords, modifier: Modifier = Modifier) {
    val locale = LocalConfiguration.current.locales[0]
    Column(modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(20.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
        keys.forEach { key ->
            Column(Modifier.testTag("recovery-key-${key.org}"), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Text(recoveryKeySentence(key, words, locale), style = MaterialTheme.typography.bodyLarge)
                if (key.state != RecoveryKeyState.NOT_KNOWN) {
                    Text(words.text(if (key.state == RecoveryKeyState.MADE) "recoveryKey.toReplace" else "recoveryKey.toMake"), style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant)
                    SelectionContainer { Text(key.command, Modifier.testTag("recovery-command-${key.org}"), style = MaterialTheme.typography.bodyMedium, fontFamily = FontFamily.Monospace) }
                }
            }
        }
        Text(words.text("recoveryKey.words"), Modifier.testTag("recovery-words"), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}
