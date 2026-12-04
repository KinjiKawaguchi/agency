package agency.android.talk.voice

import agency.android.talk.TalkWords
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier

enum class VoiceAvailability { CHECKING, UNAVAILABLE, LOCAL, SERVICE }

@Composable
fun VoiceSettingsPane(choices: VoiceChoices, availability: VoiceAvailability, words: TalkWords,
    uiLanguage: String, onEnabled: (Boolean) -> Unit, onLanguage: (VoiceLanguage) -> Unit,
    onAgree: (VoiceLanguage) -> Unit, onClose: () -> Unit, modifier: Modifier = Modifier) = Unit
