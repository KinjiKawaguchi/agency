package agency.android.inbox

import agency.android.client.talk.ConversationKey
import agency.android.talk.TalkWords
import agency.android.talk.composer.*
import agency.android.talk.voice.*
import androidx.compose.foundation.layout.*
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.unit.dp
import com.android.tools.screenshot.PreviewTest

@Composable
private fun VoiceComposerExample(listening: Boolean = false, problem: VoiceProblem? = null) {
    val ja = LocalConfiguration.current.locales[0].language == "ja"
    val words = TalkWords.forLanguage(if (ja) "ja" else "en")
    val state = MessageComposition(MessageScope("https://example.test", "alice",
        ConversationKey("acme", "app", "builder")), if (ja) "調査担当" else "Research agent",
        MessageReadiness.READY, draft = if (ja) "比較表を確認してください。" else "Please check the comparison.")
    InboxTheme { Surface { Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.TopCenter) {
        Column(Modifier.widthIn(max = 720.dp).fillMaxWidth().padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp)) {
            MessageComposer(state, {}, {}, voiceControl = { VoiceButton(listening, true, false, words, {}) })
            if (listening) VoiceInterim(if (ja) "数字の根拠も…" else "And the source of the numbers…")
            if (problem != null) VoiceNotice(problem, words, {})
        }
    } } }
}

@PreviewTest @VoiceSettingsPreviews @Composable fun VoiceComposerIdle() = VoiceComposerExample()
@PreviewTest @VoiceSettingsPreviews @Composable fun VoiceComposerListening() = VoiceComposerExample(listening = true)
@PreviewTest @VoiceSettingsPreviews @Composable fun VoiceComposerMicrophone() = VoiceComposerExample(problem = VoiceProblem.MICROPHONE)
@PreviewTest @VoiceSettingsPreviews @Composable fun VoiceComposerNetwork() = VoiceComposerExample(problem = VoiceProblem.NETWORK)
@PreviewTest @VoiceSettingsPreviews @Composable fun VoiceComposerLanguage() = VoiceComposerExample(problem = VoiceProblem.LANGUAGE)
