package agency.android.app.talk.host

import agency.android.app.AgencyApplication
import agency.android.app.settings.voice.VoicePreferences
import agency.android.app.talk.drafts.MessageDraftSession
import agency.android.app.talk.voice.*
import agency.android.talk.TalkWords
import agency.android.talk.composer.MessageEditor
import agency.android.talk.voice.*
import agency.android.talk.voice.VoiceAvailability as PaneAvailability
import android.Manifest
import android.content.pm.PackageManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.material3.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.unit.dp
import androidx.compose.runtime.*
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import android.view.ViewTreeObserver
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.core.content.ContextCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner

/** Talk's composer: the conversation's draft, open while the host is. */
@Composable
internal fun rememberHostVoice(host: HostMessages, draft: MessageDraftSession, field: MessageEditor,
    visible: () -> Boolean, onNavigation: (() -> Unit) -> (() -> Unit),
): HostVoice? {
    val spoken = remember(draft, field) { field.spoken({ draft.state.value.composition }, draft::edit) }
    return rememberFieldVoice(spoken, draft.state.collectAsState().value, { host.isOpen() && visible() }, host::onClosed, onNavigation)
}

/**
 * One field's microphone: talk's recognition, settings and words, for a talk composer or an inbox answer.
 * The permission launcher only records its result; a new press is required to start capture.
 * [observed] is what the field is drawn from: a change of it reconciles capture with the field.
 */
@Composable
internal fun rememberFieldVoice(field: SpokenField, observed: Any?, visible: () -> Boolean,
    onClosed: (() -> Unit) -> (() -> Unit) = { {} }, onNavigation: (() -> Unit) -> (() -> Unit) = { {} },
): HostVoice? {
    val context = LocalContext.current
    val application = context.applicationContext as? AgencyApplication ?: return null
    val preferences = application.voicePreferences
    val language = rememberUpdatedState(LocalConfiguration.current.locales[0].language)
    val currentVisible = rememberUpdatedState(visible)
    val owner = LocalLifecycleOwner.current
    val window = LocalWindowInfo.current
    val view = LocalView.current
    val factory = remember(context) { AndroidVoiceFactory(context) }
    val service = remember(factory) { mutableStateOf(factory.service()) }
    val input = remember(field, owner, window) {
        VoiceInput(factory, field, preferences,
            { currentVisible.value() && window.isWindowFocused && owner.lifecycle.currentState.isAtLeast(Lifecycle.State.RESUMED) },
            { ContextCompat.checkSelfPermission(context, Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED },
            factory::available, { language.value }, factory::service)
    }
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission(), input::permissionResult)
    DisposableEffect(input, owner, view, onClosed, onNavigation) {
        val lifetime = VoiceLifetime(input, owner.lifecycle, onClosed)
        val unsubscribe = onNavigation(input::stop)
        val unobserve = factory.observeService { input.stop(); service.value = factory.service() }
        val observer = view.viewTreeObserver
        val focus = ViewTreeObserver.OnWindowFocusChangeListener { if (!it) input.stop() }
        observer.addOnWindowFocusChangeListener(focus)
        onDispose {
            lifetime.close()
            unsubscribe()
            unobserve()
            if (observer.isAlive) observer.removeOnWindowFocusChangeListener(focus)
        }
    }
    // Read observable values so their change schedules reconciliation as well as gating callbacks immediately.
    val reconciled = Triple(preferences.state.collectAsState().value, observed, window.isWindowFocused)
    SideEffect { if (!reconciled.third) input.stop() else input.reconcile() }
    return HostVoice(input, preferences, factory, service, language.value) {
        if (input.press() == VoicePress.PERMISSION) launcher.launch(Manifest.permission.RECORD_AUDIO)
    }
}

internal class HostVoice(val input: VoiceInput, private val preferences: VoicePreferences,
    private val factory: AndroidVoiceFactory, private val serviceState: State<VoiceService?>, private val language: String, private val press: () -> Unit,
) : FieldVoice {
    override fun stop() = input.stop()

    @Composable override fun Button(enabled: Boolean) {
        val capture by input.captureState.collectAsState()
        val choices by preferences.state.collectAsState()
        VoiceButton(capture.listening, enabled, !choices.enabled, TalkWords.forLanguage(language), press)
    }

    @OptIn(ExperimentalMaterial3Api::class)
    @Composable override fun Feedback() {
        val capture by input.captureState.collectAsState()
        val state by input.state.collectAsState()
        val choices by preferences.state.collectAsState()
        val words = TalkWords.forLanguage(language)
        VoiceInterim(capture.partial)
        val problem = if (state.permissionRefused) VoiceProblem.MICROPHONE else capture.failure?.let {
            when (it) {
                VoiceFailure.MICROPHONE -> VoiceProblem.MICROPHONE
                VoiceFailure.NETWORK -> VoiceProblem.NETWORK
                VoiceFailure.LANGUAGE -> VoiceProblem.LANGUAGE
                VoiceFailure.FAILED -> VoiceProblem.FAILED
            }
        }
        if (problem != null) VoiceNotice(problem, words, input::dismissNotice)
        if (state.settingsOpen) ModalBottomSheet(onDismissRequest = input::dismissSettings,
            shape = RoundedCornerShape(topStart = 20.dp, topEnd = 20.dp)) {
            val available = factory.available()
            val service = serviceState.value
            val shown = when {
                available.local && available.service -> PaneAvailability.BOTH
                available.local -> PaneAvailability.LOCAL
                available.service -> PaneAvailability.SERVICE
                else -> PaneAvailability.UNAVAILABLE
            }
            VoiceSettingsPane(choices, shown, words, language, input::enabled, input::language,
                { input.agree(it, service) }, input::dismissSettings, onMode = input::mode, service = service)
        }
    }
}
