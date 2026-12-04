package agency.android.talk.voice

import agency.android.talk.TalkWords
import agency.android.talk.TalkIcon
import agency.android.inbox.R
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.dp

enum class VoiceAvailability { CHECKING, UNAVAILABLE, LOCAL, SERVICE, BOTH }

@Composable
fun VoiceSettingsPane(choices: VoiceChoices, availability: VoiceAvailability, words: TalkWords,
    uiLanguage: String, onEnabled: (Boolean) -> Unit, onLanguage: (VoiceLanguage) -> Unit,
    onAgree: (VoiceLanguage) -> Unit, onClose: () -> Unit, modifier: Modifier = Modifier,
    onMode: (VoiceMode) -> Unit = {}) {
    Column(modifier.verticalScroll(rememberScrollState()).padding(20.dp)
        .semantics { paneTitle = words.text("voice.use") }, verticalArrangement = Arrangement.spacedBy(16.dp)) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Text(words.text("voice.use"), Modifier.weight(1f).semantics { heading() }, style = MaterialTheme.typography.titleMedium)
            IconButton(onClick = onClose) { TalkIcon(R.drawable.talk_close, words.text("icon.close")) }
        }
        if (availability == VoiceAvailability.UNAVAILABLE) {
            VoiceSettingNote(words.text("voice.unavailable"))
        } else {
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Text(words.text("voice.use"), Modifier.weight(1f))
                Switch(choices.enabled, onEnabled, Modifier.testTag("voice-enabled")
                    .semantics { contentDescription = words.text("voice.use") })
            }
            if (choices.enabled) VoiceSettingDetails(choices, availability, words, uiLanguage, onLanguage, onAgree)
        }
    }
}

@Composable
private fun VoiceSettingDetails(choices: VoiceChoices, availability: VoiceAvailability, words: TalkWords,
    uiLanguage: String, onLanguage: (VoiceLanguage) -> Unit, onAgree: (VoiceLanguage) -> Unit) {
    val language = choices.spokenLanguage(uiLanguage)
    Column {
        Text(words.text("voice.language"), style = MaterialTheme.typography.bodyMedium)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            VoiceLanguage.entries.forEach { one ->
                FilterChip(language == one, { onLanguage(one) }, shape = RoundedCornerShape(50), label = {
                    Text(words.text(if (one == VoiceLanguage.JAPANESE) "voice.japanese" else "voice.english"))
                })
            }
        }
    }
    when (availability) {
        VoiceAvailability.CHECKING -> VoiceSettingNote(words.text("voice.checking"))
        VoiceAvailability.LOCAL, VoiceAvailability.BOTH -> VoiceSettingNote(words.text("voice.onDevice"))
        VoiceAvailability.SERVICE -> Column(Modifier.testTag("voice-consent"), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Text(words.text("voice.note"), style = MaterialTheme.typography.bodyMedium)
            if (choices.consented(language)) VoiceSettingNote(words.text("voice.agreed"))
            else Button(onClick = { onAgree(language) }) { Text(words.text("voice.agree")) }
        }
        VoiceAvailability.UNAVAILABLE -> Unit
    }
}

@Composable
private fun VoiceSettingNote(text: String) = Text(text, Modifier.semantics { liveRegion = LiveRegionMode.Polite },
    style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
