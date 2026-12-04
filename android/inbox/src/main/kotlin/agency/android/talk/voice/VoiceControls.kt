package agency.android.talk.voice

import agency.android.talk.TalkWords
import androidx.compose.runtime.Composable

/** Only fixed, agreed notices cross this presentation boundary. */
enum class VoiceProblem { MICROPHONE, NETWORK, LANGUAGE, FAILED }
@Composable fun VoiceButton(listening: Boolean, enabled: Boolean, off: Boolean, words: TalkWords, onPress: () -> Unit) = Unit
@Composable fun VoiceInterim(text: String?) = Unit
@Composable fun VoiceNotice(problem: VoiceProblem, words: TalkWords, onDismiss: () -> Unit) = Unit
