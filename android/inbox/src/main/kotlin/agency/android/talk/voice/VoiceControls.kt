package agency.android.talk.voice

import agency.android.client.text.shownText
import agency.android.inbox.R
import agency.android.talk.TalkIcon
import agency.android.talk.TalkWords
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.text.style.LineBreak
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.dp

/** Only fixed, agreed notices cross this presentation boundary. */
enum class VoiceProblem { MICROPHONE, NETWORK, LANGUAGE, FAILED }

@Composable
fun VoiceButton(listening: Boolean, enabled: Boolean, off: Boolean, words: TalkWords, onPress: () -> Unit) {
    val colors = MaterialTheme.colorScheme
    IconToggleButton(checked = listening, onCheckedChange = { onPress() }, enabled = enabled,
        modifier = Modifier.size(44.dp), colors = IconButtonDefaults.iconToggleButtonColors(
            checkedContainerColor = colors.onSurface.copy(alpha = if (colors.surface.luminance() < .5f) .1f else .07f),
            checkedContentColor = colors.onSurface)) {
        TalkIcon(R.drawable.talk_mic, words.text(if (off) "voice.offTitle" else "voice.use"))
    }
}

@Composable
fun VoiceInterim(text: String?) {
    if (text != null) Text(shownText(text), Modifier.testTag("voice-interim")
        .semantics { liveRegion = LiveRegionMode.Polite }, style = MaterialTheme.typography.bodySmall,
        color = MaterialTheme.colorScheme.onSurfaceVariant)
}

@Composable
fun VoiceNotice(problem: VoiceProblem, words: TalkWords, onDismiss: () -> Unit) {
    val key = when (problem) {
        VoiceProblem.MICROPHONE -> "voice.microphone"
        VoiceProblem.NETWORK -> "voice.network"
        VoiceProblem.LANGUAGE -> "voice.unsupported"
        VoiceProblem.FAILED -> "voice.failed"
    }
    Snackbar(Modifier.testTag("voice-notice"), shape = RoundedCornerShape(20.dp),
        containerColor = MaterialTheme.colorScheme.onSurface, contentColor = MaterialTheme.colorScheme.surface,
        dismissActionContentColor = MaterialTheme.colorScheme.surface, dismissAction = {
        IconButton(onClick = onDismiss) { TalkIcon(R.drawable.talk_close, words.text("icon.close")) }
    }) { Text(words.text(key), style = MaterialTheme.typography.bodyMedium.copy(lineBreak = LineBreak.Heading)) }
}
