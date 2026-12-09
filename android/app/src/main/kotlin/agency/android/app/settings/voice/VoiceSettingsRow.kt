package agency.android.app.settings.voice

import agency.android.app.AgencyApplication
import agency.android.app.talk.voice.AndroidVoiceFactory
import agency.android.settings.SettingsRow
import agency.android.settings.SettingsValue
import agency.android.settings.SettingsWords
import agency.android.talk.TalkWords
import agency.android.talk.voice.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner

/** The voice row as the host lists it: what this device can do is read again when the app returns and when the default service changes. */
@Composable
internal fun hostVoiceRow(enabled: Boolean): SettingsRow {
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
    return voiceSettingsRow(preferences, shown, service, enabled, factory::service)
}

/** The shell edits the same choices used by the composer; it never creates a recognizer. */
@Composable
internal fun voiceSettingsRow(preferences: VoicePreferences, availability: VoiceAvailability,
    service: VoiceService?, enabled: Boolean, currentService: () -> VoiceService?): SettingsRow {
    val language = LocalConfiguration.current.locales[0].language
    val words = TalkWords.forLanguage(language)
    val choices by preferences.state.collectAsState()
    val value = when {
        availability == VoiceAvailability.UNAVAILABLE -> words.text("voice.value.unavailable")
        !choices.enabled -> words.text("voice.value.off")
        else -> "${words.text("voice.value.on")} · ${words.text(if (choices.spokenLanguage(language) == VoiceLanguage.JAPANESE)
            "voice.japanese" else "voice.english")}"
    }
    return SettingsRow("voice", words.text("voice.use"), SettingsWords.forLanguage(language).text("about.voice"), SettingsValue.Text(value)) {
        VoiceSettingsPane(choices, availability, words, language,
            onEnabled = { if (enabled) preferences.setEnabled(it) },
            onLanguage = { if (enabled) preferences.setLanguage(it) },
            onAgree = { chosen -> if (enabled && service != null && currentService()?.packageName == service.packageName)
                preferences.agree(chosen, service.packageName) },
            onClose = {}, modifier = Modifier.weight(1f), showsHeader = false,
            onMode = { if (enabled) preferences.setMode(choices.spokenLanguage(language), it) }, service = service)
    }
}
