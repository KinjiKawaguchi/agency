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
class MessageHostUnexpectedScreenTest : MessageHostScreenSupport() {
    @Test fun unexpectedJaPhoneLight() = unexpected("ja", "ja-phone-light")
    @Test @Config(qualifiers = "ja-w390dp-h844dp-night") fun unexpectedJaPhoneDark() = unexpected("ja", "ja-phone-dark")
    @Test @Config(qualifiers = "ja-w1280dp-h900dp") fun unexpectedJaWideLight() = unexpected("ja", "ja-wide-light")
    @Test @Config(qualifiers = "ja-w1280dp-h900dp-night") fun unexpectedJaWideDark() = unexpected("ja", "ja-wide-dark")
    @Test @Config(qualifiers = "en-w390dp-h844dp") fun unexpectedEnPhoneLight() = unexpected("en", "en-phone-light")
    @Test @Config(qualifiers = "en-w390dp-h844dp-night") fun unexpectedEnPhoneDark() = unexpected("en", "en-phone-dark")
    @Test @Config(qualifiers = "en-w1280dp-h900dp") fun unexpectedEnWideLight() = unexpected("en", "en-wide-light")
    @Test @Config(qualifiers = "en-w1280dp-h900dp-night") fun unexpectedEnWideDark() = unexpected("en", "en-wide-dark")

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
}
