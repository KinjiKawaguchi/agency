package agency.android.app.talk.host

import agency.android.app.talk.drafts.*
import agency.android.app.AgencyApplication
import agency.android.app.talk.voice.answer
import android.Manifest
import androidx.activity.result.ActivityResultRegistry
import androidx.activity.result.ActivityResultRegistryOwner
import androidx.activity.result.contract.ActivityResultContract
import androidx.activity.compose.LocalActivityResultRegistryOwner
import androidx.core.app.ActivityOptionsCompat
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.text.TextRange
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.shadows.ShadowSpeechRecognizer
import agency.android.app.talk.outbox.*
import agency.android.app.talk.storage.*
import agency.android.client.talk.*
import agency.android.inbox.InboxTheme
import agency.android.talk.TalkWords
import agency.android.talk.composer.*
import agency.android.talk.conversation.*
import android.graphics.Bitmap
import android.graphics.Canvas
import android.view.inspector.WindowInspector
import androidx.compose.runtime.*
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import java.io.File
import java.time.Clock
import java.time.Instant
import java.time.ZoneOffset
import kotlinx.coroutines.*
import org.junit.*
import org.junit.Assert.*
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@OptIn(ExperimentalTestApi::class)
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "ja-w390dp-h844dp")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class MessageHostScreenTest {
    @get:Rule val compose = createComposeRule()
    @get:Rule val temporary = TemporaryFolder()
    private val f = MessageStoreFixture()
    private val key = ConversationKey("acme", "app", "worker-7")
    private val jobs = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private var host: HostMessages? = null
    private var voiceVisible = true
    private var stopForNavigation: () -> Unit = {}
    private var registry: ActivityResultRegistry? = null
    private var broken = false
    private var failDraft = false
    private var posts = 0
    private var signs = 0
    private var beforeSign: () -> Unit = {}
    private var reads = 0
    private var authorized = true
    private var signIn = false
    private val store get() = FileMessageStore(File(temporary.root, "messages"), syncDirectory = {})
    private val drafts get() = FileMessageDraftStore(File(temporary.root, "drafts"), syncDirectory = {})
    private var conversation = Conversation("acme", "app", "App", "worker-7", "Research agent", false,
        emptyList(), readAt = "2026-12-04T00:00:01Z")

    @After fun close() { compose.runOnIdle { host?.close(); jobs.cancel() } }

    @Test fun unreadableJa() = unreadable("ja", "ja-phone-light")
    @Test @Config(qualifiers = "en-w390dp-h844dp-night") fun unreadableEn() = unreadable("en", "en-phone-dark")
    @Test @Config(qualifiers = "ja-w390dp-h844dp-night") fun unreadableJaDark() = unreadable("ja", "ja-phone-dark")
    @Test @Config(qualifiers = "ja-w1280dp-h900dp") fun unreadableJaWide() = unreadable("ja", "ja-wide-light")
    @Test @Config(qualifiers = "ja-w1280dp-h900dp-night") fun unreadableJaWideDark() = unreadable("ja", "ja-wide-dark")
    @Test @Config(qualifiers = "en-w390dp-h844dp") fun unreadableEnLight() = unreadable("en", "en-phone-light")
    @Test @Config(qualifiers = "en-w1280dp-h900dp") fun unreadableEnWide() = unreadable("en", "en-wide-light")
    @Test @Config(qualifiers = "en-w1280dp-h900dp-night") fun unreadableEnWideDark() = unreadable("en", "en-wide-dark")
    @Test fun unexpectedJaPhoneLight() = unexpected("ja", "ja-phone-light")
    @Test @Config(qualifiers = "ja-w390dp-h844dp-night") fun unexpectedJaPhoneDark() = unexpected("ja", "ja-phone-dark")
    @Test @Config(qualifiers = "ja-w1280dp-h900dp") fun unexpectedJaWideLight() = unexpected("ja", "ja-wide-light")
    @Test @Config(qualifiers = "ja-w1280dp-h900dp-night") fun unexpectedJaWideDark() = unexpected("ja", "ja-wide-dark")
    @Test @Config(qualifiers = "en-w390dp-h844dp") fun unexpectedEnPhoneLight() = unexpected("en", "en-phone-light")
    @Test @Config(qualifiers = "en-w390dp-h844dp-night") fun unexpectedEnPhoneDark() = unexpected("en", "en-phone-dark")
    @Test @Config(qualifiers = "en-w1280dp-h900dp") fun unexpectedEnWideLight() = unexpected("en", "en-wide-light")
    @Test @Config(qualifiers = "en-w1280dp-h900dp-night") fun unexpectedEnWideDark() = unexpected("en", "en-wide-dark")

    @Test fun aQueuedMessageHasNoAddedStatusOrActions() {
        authorized = false; show(MessagePhase.QUEUED)
        val words = TalkWords.forLanguage("ja")
        compose.onNodeWithText("Please check 日本語 😀").assertExists()
        compose.onNodeWithText(words.text("host.sendAgain")).assertDoesNotExist()
        compose.onNodeWithText(words.text("host.discard")).assertDoesNotExist()
        compose.onNodeWithText(words.text("composer.sending")).assertDoesNotExist()
        assertEquals(0, posts)
        capture("queued-ja-phone-light")
    }

    @Test fun aStoppedMessageHasSendAgainAndDiscard() {
        show(MessagePhase.STOPPED)
        val words = TalkWords.forLanguage("ja")
        compose.onNodeWithText(words.text("host.stopped")).assertExists()
        compose.onNodeWithText(words.text("host.sendAgain")).assertExists()
        compose.onNodeWithText(words.text("host.discard")).performClick()
        compose.runOnIdle { assertTrue(store.read(f.scope).entries.isEmpty()) }
        assertEquals(0, posts)
    }

    @Test fun signInNamesTheMessageOnceForTheGroup() = signInGroup("ja")
    @Test @Config(qualifiers = "en-w390dp-h844dp") fun signInGroupEn() = signInGroup("en")

    private fun signInGroup(language: String) {
        signIn = true; show(MessagePhase.SIGN_IN)
        val words = TalkWords.forLanguage(language)
        compose.onAllNodesWithText(words.text("host.signIn")).assertCountEquals(1)
        compose.onNodeWithText(words.text("composer.signIn")).assertDoesNotExist()
        compose.onNodeWithContentDescription(words.text("icon.send")).assertIsNotEnabled()
        assertEquals(0, posts)
        capture("sign-in-$language-phone-light")
    }

    @Test fun refusedJaUsesFixedWordsAndOnlySendAgain() = refused("ja")
    @Test @Config(qualifiers = "en-w390dp-h844dp") fun refusedEnUsesFixedWordsAndOnlySendAgain() = refused("en")

    private fun refused(language: String) {
        val words = TalkWords.forLanguage(language)
        conversation = conversation.copy(entries = listOf(ConversationEntry("node-message", "2026-12-04T00:00:00Z",
            "message", "Please read", "refused", "SECRET NODE ENGLISH ERROR")))
        show(null)
        compose.onNodeWithText(words.text("refusal.lead") + words.text("refusal.lines.node")).assertExists()
        compose.onNodeWithText("SECRET NODE ENGLISH ERROR").assertDoesNotExist()
        compose.onNodeWithText(words.text("host.discard")).assertDoesNotExist()
        compose.onNodeWithText(words.text("host.sendAgain")).performClick()
        compose.onNodeWithTag("message-field").assertTextContains("Please read")
        assertEquals(0, posts); assertEquals(0, signs)
    }

    private fun unreadable(language: String, name: String) {
        val words = TalkWords.forLanguage(language)
        broken = true; show(null)
        compose.onNodeWithText(words.text("host.unreadable")).assertExists()
        compose.onNodeWithText(words.text("nothingWritten")).assertDoesNotExist()
        compose.onNodeWithTag("message-field").performTextInput("New text")
        compose.onNodeWithContentDescription(words.text("icon.send")).assertIsNotEnabled()
        assertEquals(0, signs); assertEquals(0, posts)
        compose.runOnIdle { assertEquals("New text", drafts.read(DraftScope(f.scope, key)).text) }
        capture("unreadable-$name")
        compose.runOnIdle { failDraft = true }
        compose.onNodeWithTag("message-field").performTextInput(" added")
        compose.onNodeWithText(words.text("composer.draftNotKept")).assertExists()
        val withoutClaim = words.text("host.unreadable").replace(words.text("composer.draftKeptClaim"), "").trim()
        compose.onNodeWithText(withoutClaim).assertExists()
        compose.runOnIdle { broken = false }
        compose.onNodeWithText(words.text("retry")).performClick()
        compose.onNodeWithText(withoutClaim).assertDoesNotExist()
        compose.onNodeWithContentDescription(words.text("icon.send")).assertIsEnabled()
    }

    private fun unexpected(language: String, name: String) {
        val words = TalkWords.forLanguage(language)
        show(MessagePhase.UNEXPECTED)
        compose.onNodeWithText(words.text("host.unexpected")).assertExists()
        compose.onNodeWithText(words.text("retry")).assertExists().performClick()
        compose.onNodeWithText(words.text("host.unexpected")).assertExists()
        assertEquals(1, reads); assertEquals(0, posts)
        compose.onNodeWithText(words.text("host.sendAgain")).assertExists()
        compose.onNodeWithText(words.text("host.discard")).assertExists()
        capture("unexpected-$name")
        compose.onNodeWithText(words.text("host.sendAgain")).performClick()
        compose.onNodeWithText(words.text("host.unexpected")).assertDoesNotExist()
        compose.onNodeWithTag("message-field").assertTextContains("Please check 日本語 😀")
        compose.runOnIdle { assertTrue(store.read(f.scope).entries.isEmpty()) }
        assertEquals(0, signs); assertEquals(0, posts)
        capture("write-again-$name")
    }

    @Test fun voiceFinalEditsOnlyTheDraftAndSendStopsBeforeSigning() {
        prepareVoice(); show(null)
        compose.onNodeWithTag("message-field").performTextReplacement("Please build")
        compose.onNodeWithTag("message-field").performTextInputSelection(TextRange(6))
        compose.onNodeWithContentDescription("声で入力").performClick().assertIsOn()
        val native = shadowOf(ShadowSpeechRecognizer.getLatestSpeechRecognizer())
        compose.runOnIdle { native.triggerOnPartialResults(answer("still recognizing")) }
        compose.onNodeWithTag("voice-interim").assertTextContains("still recognizing")
        compose.onNodeWithTag("message-field").assertTextContains("Please build")
        compose.runOnIdle { native.triggerOnResults(answer("check")) }
        compose.onNodeWithTag("message-field").assertTextContains("Pleasecheck build")
        assertEquals(0, signs); assertEquals(0, posts)
        compose.onNodeWithContentDescription("声で入力").performClick()
        val active = shadowOf(ShadowSpeechRecognizer.getLatestSpeechRecognizer())
        beforeSign = { assertTrue(active.isDestroyed) }
        compose.onNodeWithContentDescription(TalkWords.forLanguage("ja").text("icon.send")).performClick()
        compose.runOnIdle { active.triggerOnResults(answer("late")); assertEquals(1, signs) }
        compose.onNodeWithTag("message-field").assertTextContains("")
    }

    @Test fun keyboardSendStopsTheRecognizerBeforeSigning() {
        prepareVoice(); show(null)
        compose.onNodeWithTag("message-field").performTextReplacement("Please check")
        compose.onNodeWithContentDescription("声で入力").performClick()
        val native = shadowOf(ShadowSpeechRecognizer.getLatestSpeechRecognizer())
        beforeSign = { assertTrue(native.isDestroyed) }
        compose.onNodeWithTag("message-field").performKeyInput { keyDown(Key.CtrlLeft); pressKey(Key.Enter); keyUp(Key.CtrlLeft) }
        compose.runOnIdle { assertEquals(1, signs) }
    }

    @Test fun disconnectStopsBeforeAnotherFrameAndNeverRestarts() {
        prepareVoice(); show(null)
        compose.onNodeWithTag("message-field").performTextReplacement("Keep this")
        compose.onNodeWithContentDescription("声で入力").performClick()
        val native = shadowOf(ShadowSpeechRecognizer.getLatestSpeechRecognizer())
        compose.runOnIdle {
            requireNotNull(host).close()
            assertTrue(native.isDestroyed)
            native.triggerOnResults(answer("late"))
        }
        compose.onNodeWithTag("message-field").assertTextContains("Keep this")
        assertEquals(0, signs)
    }

    @Test fun offOpensOnlyVoiceSettingsAndEnablingDoesNotStart() {
        prepareVoice()
        (RuntimeEnvironment.getApplication() as AgencyApplication).voicePreferences.setEnabled(false)
        show(null)
        compose.onNodeWithContentDescription("声で入力はオフです。設定を開きます").performClick()
        val screen = RuntimeEnvironment.getApplication().resources.configuration
        capture("voice-settings-${screen.screenWidthDp}-${screen.uiMode}")
        compose.onNodeWithTag("voice-enabled").performClick()
        compose.runOnIdle { assertNull(ShadowSpeechRecognizer.getLatestSpeechRecognizer()) }
        compose.onNodeWithContentDescription(TalkWords.forLanguage("ja").text("icon.close")).performClick()
        compose.onNodeWithContentDescription("声で入力").performClick().assertIsOn()
    }

    @Test @Config(qualifiers = "ja-w1280dp-h900dp-night")
    fun offOpensWideDark() = offOpensOnlyVoiceSettingsAndEnablingDoesNotStart()

    @Test fun permissionResultNeverStartsUntilTheNextPress() {
        ShadowSpeechRecognizer.setIsOnDeviceRecognitionAvailable(true)
        shadowOf(RuntimeEnvironment.getApplication()).denyPermissions(Manifest.permission.RECORD_AUDIO)
        var request: Int? = null
        registry = object : ActivityResultRegistry() {
            override fun <I, O> onLaunch(code: Int, contract: ActivityResultContract<I, O>, input: I,
                options: ActivityOptionsCompat?) { request = code }
        }
        show(null)
        compose.onNodeWithContentDescription("声で入力").performClick()
        compose.runOnIdle {
            assertNotNull(request)
            assertNull(ShadowSpeechRecognizer.getLatestSpeechRecognizer())
            shadowOf(RuntimeEnvironment.getApplication()).grantPermissions(Manifest.permission.RECORD_AUDIO)
            requireNotNull(registry).dispatchResult(requireNotNull(request), true)
        }
        compose.waitForIdle()
        assertNull(ShadowSpeechRecognizer.getLatestSpeechRecognizer())
        compose.onNodeWithContentDescription("声で入力").performClick().assertIsOn()
    }

    @Test fun leavingTheConversationRejectsResultsBeforeRecomposition() {
        prepareVoice(); show(null)
        compose.onNodeWithTag("message-field").performTextReplacement("Keep this")
        compose.onNodeWithContentDescription("声で入力").performClick()
        val native = shadowOf(ShadowSpeechRecognizer.getLatestSpeechRecognizer())
        compose.runOnIdle { voiceVisible = false; native.triggerOnResults(answer("late")) }
        compose.onNodeWithTag("message-field").assertTextContains("Keep this")
        assertEquals(0, signs)
    }

    @Test fun navigationAwayAndBackStopsWithoutWaitingForRecomposition() {
        prepareVoice(); show(null)
        compose.onNodeWithTag("message-field").performTextReplacement("Keep this")
        compose.onNodeWithContentDescription("声で入力").performClick()
        val native = shadowOf(ShadowSpeechRecognizer.getLatestSpeechRecognizer())
        compose.runOnIdle {
            stopForNavigation(); voiceVisible = false
            stopForNavigation(); voiceVisible = true
            assertTrue(native.isDestroyed)
            native.triggerOnResults(answer("late"))
        }
        compose.onNodeWithTag("message-field").assertTextContains("Keep this")
        assertEquals(0, signs)
    }

    @Test fun focusAwayAndBackStopsSynchronouslyWithoutRestarting() {
        prepareVoice(); show(null)
        compose.onNodeWithTag("message-field").performTextReplacement("Keep this")
        compose.onNodeWithContentDescription("声で入力").performClick()
        val native = shadowOf(ShadowSpeechRecognizer.getLatestSpeechRecognizer())
        compose.runOnIdle {
            val observer = WindowInspector.getGlobalWindowViews().last { it.isShown }.viewTreeObserver
            val dispatch = android.view.ViewTreeObserver::class.java
                .getDeclaredMethod("dispatchOnWindowFocusChange", Boolean::class.javaPrimitiveType)
            dispatch.isAccessible = true
            dispatch.invoke(observer, false)
            assertTrue(native.isDestroyed)
            dispatch.invoke(observer, true)
            native.triggerOnResults(answer("late"))
        }
        compose.onNodeWithTag("message-field").assertTextContains("Keep this")
        assertEquals(0, signs)
    }

    private fun prepareVoice() {
        ShadowSpeechRecognizer.setIsOnDeviceRecognitionAvailable(true)
        shadowOf(RuntimeEnvironment.getApplication()).grantPermissions(Manifest.permission.RECORD_AUDIO)
    }

    private fun show(phase: MessagePhase?) {
        if (phase != null) store.write(store.read(f.scope), listOf(f.entry(phase = phase)))
        val storage = HostTalkStorage(object : MessageStore by store {
            override fun read(scope: agency.android.app.enrollment.KeyScope): MessageSnapshot {
                if (broken) throw MessageStoreUnavailable()
                return store.read(scope)
            }
        }, object : MessageDraftStore by drafts {
            override fun write(previous: DraftSnapshot, text: String): DraftSnapshot? {
                if (failDraft) throw DraftUnavailable()
                return drafts.write(previous, text)
            }
        }, FileTalkRetirements(File(temporary.root, "retired"), syncDirectory = {}))
        val port = object : MessageHostPort {
            override suspend fun refresh(): Map<String, MessageReadiness> {
                if (signIn) throw agency.android.client.node.NodeFailure(agency.android.client.node.Failure.NOT_ADMITTED)
                return mapOf("acme" to MessageReadiness.READY)
            }
            override suspend fun sign(submission: MessageSubmission): KeptMessage { beforeSign(); signs++; return f.entry(text = submission.text) }
            override suspend fun authorized(message: KeptMessage) = authorized
            override suspend fun send(message: KeptMessage): MessageSendResult { posts++; return MessageSendResult.Accepted }
        }
        compose.runOnIdle { host = HostMessages(f.scope, jobs, storage, port,
            Clock.fixed(Instant.parse("2026-12-04T00:00:01Z"), ZoneOffset.UTC), Dispatchers.Main.immediate, { true }, {}) }
        val model = requireNotNull(host)
        compose.setContent { InboxTheme {
            val registryOwner = registry?.let { one -> object : ActivityResultRegistryOwner {
                override val activityResultRegistry = one
            } } ?: requireNotNull(LocalActivityResultRegistryOwner.current)
            CompositionLocalProvider(LocalActivityResultRegistryOwner provides registryOwner) {
            val writing = hostMessageWriting(model, conversation, null, true,
                { reads++; model.refresh() }, {}, visible = { voiceVisible },
                onNavigation = { stop -> stopForNavigation = stop; { stopForNavigation = {} } })
            ConversationScreen(ConversationState(read = agency.android.client.reading.Reading.Complete(conversation)), {}, {}, {}, writing = writing)
            }
        } }
    }

    private fun capture(name: String) {
        val directory = File(System.getProperty("agency.captures"), "sending-host").apply { mkdirs() }
        compose.runOnIdle {
            val view = WindowInspector.getGlobalWindowViews().last { it.isShown }
            val bitmap = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)
            view.draw(Canvas(bitmap))
            File(directory, "$name.png").outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
            bitmap.recycle()
        }
    }
}
