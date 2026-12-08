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
class MessageHostUnreadableScreenTest : MessageHostScreenSupport() {
    @Test fun unreadableJa() = unreadable("ja", "ja-phone-light")
    @Test @Config(qualifiers = "en-w390dp-h844dp-night") fun unreadableEn() = unreadable("en", "en-phone-dark")
    @Test @Config(qualifiers = "ja-w390dp-h844dp-night") fun unreadableJaDark() = unreadable("ja", "ja-phone-dark")
    @Test @Config(qualifiers = "ja-w1280dp-h900dp") fun unreadableJaWide() = unreadable("ja", "ja-wide-light")
    @Test @Config(qualifiers = "ja-w1280dp-h900dp-night") fun unreadableJaWideDark() = unreadable("ja", "ja-wide-dark")
    @Test @Config(qualifiers = "en-w390dp-h844dp") fun unreadableEnLight() = unreadable("en", "en-phone-light")
    @Test @Config(qualifiers = "en-w1280dp-h900dp") fun unreadableEnWide() = unreadable("en", "en-wide-light")
    @Test @Config(qualifiers = "en-w1280dp-h900dp-night") fun unreadableEnWideDark() = unreadable("en", "en-wide-dark")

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
}
