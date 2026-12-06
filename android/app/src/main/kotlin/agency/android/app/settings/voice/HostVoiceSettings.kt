package agency.android.app.settings.voice

import agency.android.app.AgencyApplication
import agency.android.app.talk.voice.AndroidVoiceFactory
import agency.android.talk.TalkWords
import agency.android.talk.voice.*
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.text.font.FontWeight
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner

/** The shell edits the same choices used by the composer; it never creates a recognizer. */
@Composable
internal fun HostVoiceSettings(enabled: Boolean) {
    val context = LocalContext.current
    val app = context.applicationContext as AgencyApplication
    val preferences = app.voicePreferences
    val factory = remember(context) { AndroidVoiceFactory(context) }
    val owner = LocalLifecycleOwner.current
    var revision by remember { mutableIntStateOf(0) }
    DisposableEffect(factory, owner) {
        val unsubscribe = factory.observeService { revision++ }
        val observer = LifecycleEventObserver { _, event -> if (event == Lifecycle.Event.ON_RESUME) revision++ }
        owner.lifecycle.addObserver(observer)
        onDispose { unsubscribe(); owner.lifecycle.removeObserver(observer) }
    }
    val availability = remember(factory, revision) { factory.available() }
    val service = remember(factory, revision) { factory.service() }
    val shown = when {
        availability.local && availability.service -> VoiceAvailability.BOTH
        availability.local -> VoiceAvailability.LOCAL
        availability.service -> VoiceAvailability.SERVICE
        else -> VoiceAvailability.UNAVAILABLE
    }
    VoiceSettingsDestination(preferences, shown, service, enabled, factory::service)
}

@Composable
internal fun VoiceSettingsDestination(preferences: VoicePreferences, availability: VoiceAvailability,
    service: VoiceService?, enabled: Boolean, currentService: () -> VoiceService?) {
    val language = LocalConfiguration.current.locales[0].language
    val words = TalkWords.forLanguage(language)
    val choices by preferences.state.collectAsState()
    var opened by remember { mutableStateOf(false) }
    BackHandler(enabled = opened) { opened = false }
    if (opened) VoiceSettingsPane(choices, availability, words, language,
        onEnabled = { if (enabled) preferences.setEnabled(it) },
        onLanguage = { if (enabled) preferences.setLanguage(it) },
        onAgree = { chosen -> if (enabled && service != null && currentService()?.packageName == service.packageName)
            preferences.agree(chosen, service.packageName) },
        onClose = { opened = false },
        onMode = { if (enabled) preferences.setMode(choices.spokenLanguage(language), it) }, service = service)
    else VoiceSettingsRow(choices, availability, words, language, enabled) { opened = true }
}

@Composable
private fun VoiceSettingsRow(choices: VoiceChoices, availability: VoiceAvailability, words: TalkWords,
    uiLanguage: String, enabled: Boolean, onOpen: () -> Unit) {
    val language = words.text(if (choices.spokenLanguage(uiLanguage) == VoiceLanguage.JAPANESE)
        "voice.japanese" else "voice.english")
    val value = when {
        availability == VoiceAvailability.UNAVAILABLE -> words.text("voice.value.unavailable")
        !choices.enabled -> words.text("voice.value.off")
        else -> "${words.text("voice.value.on")} · $language"
    }
    Column(Modifier.fillMaxWidth().padding(20.dp)) {
        Text(words.text("settings.input"), fontSize = 13.sp, fontWeight = FontWeight.Normal,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.padding(start = 4.dp, bottom = 6.dp).semantics { heading() })
        HorizontalDivider()
        Row(Modifier.fillMaxWidth().heightIn(min = 52.dp).clickable(enabled, role = Role.Button, onClick = onOpen)
            .padding(start = 4.dp, end = 16.dp, top = 10.dp, bottom = 10.dp), verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Text(words.text("voice.use"), Modifier.weight(1f))
            Text(value, color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)
        }
        HorizontalDivider()
    }
}
