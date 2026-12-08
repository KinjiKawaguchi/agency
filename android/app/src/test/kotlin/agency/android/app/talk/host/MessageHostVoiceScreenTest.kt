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
class MessageHostVoiceScreenTest : MessageHostScreenSupport() {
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
}
