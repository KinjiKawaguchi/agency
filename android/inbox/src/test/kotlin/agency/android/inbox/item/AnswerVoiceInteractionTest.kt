package agency.android.inbox.item

import agency.android.inbox.InboxTheme
import agency.android.inbox.InboxWords
import agency.android.talk.voice.FieldVoice
import agency.android.talk.voice.LocalFieldVoice
import agency.android.talk.voice.SpokenField
import agency.android.talk.voice.VoiceLanguage
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.text.TextRange
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** The answer field of a request takes talk's voice (agency#4662): what is heard goes into the field, and only a press sends it. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class AnswerVoiceInteractionTest {
    @get:Rule val compose = createComposeRule()
    private val item = fixtureItem()

    /** Stands in for the host's microphone: it keeps the field it was given and counts its stops. */
    private class HeldVoice : FieldVoice {
        var field: SpokenField? = null
        var stops = 0
        @Composable override fun Button(enabled: Boolean) { Box(Modifier.testTag("held-mic")) }
        @Composable override fun Feedback() = Unit
        override fun stop() { stops += 1 }
    }

    private fun show(voice: HeldVoice?, draft: () -> ItemDraft, onChange: (ItemDraft) -> Unit, onRespond: (ItemResponse) -> Unit = {}) {
        compose.setContent { InboxTheme {
            CompositionLocalProvider(LocalFieldVoice provides { field -> voice?.also { it.field = field } }) {
                Column(Modifier.verticalScroll(rememberScrollState())) {
                    ItemDecideBox(item, draft(), true, InboxWords.forLanguage("en"), onChange, onRespond)
                }
            }
        } }
    }

    @Test fun finalSpeechGoesIntoTheAnswerAtTheCursorAndSendsNothing() {
        val voice = HeldVoice()
        var draft by mutableStateOf(ItemDraft(item.key, "go", "Ship Friday"))
        var sent = emptyList<ItemResponse>()
        show(voice, { draft }, { draft = it }) { sent = sent + it }
        compose.onNodeWithTag("held-mic").performScrollTo().assertExists()
        compose.onNodeWithTag("answer-text").performScrollTo().performTextInputSelection(TextRange(4))
        compose.runOnIdle {
            val field = requireNotNull(voice.field)
            assertTrue(field.insert(requireNotNull(field.lease()), "on", VoiceLanguage.ENGLISH))
        }
        compose.runOnIdle {
            assertEquals("Ship on Friday", draft.text)
            assertEquals("go", draft.choice)
            assertTrue(sent.isEmpty())
        }
        compose.onNodeWithTag("answer-text").assertTextContains("Ship on Friday")
    }

    @Test fun speechHeardBeforeTheFieldChangedIsLetGo() {
        val voice = HeldVoice()
        var draft by mutableStateOf(ItemDraft(item.key, "go", "Ship"))
        show(voice, { draft }, { draft = it })
        val lease = compose.runOnIdle { requireNotNull(requireNotNull(voice.field).lease()) }
        compose.onNodeWithTag("answer-text").performScrollTo().performTextReplacement("Ship today")
        compose.runOnIdle {
            assertFalse(requireNotNull(voice.field).insert(lease, "late", VoiceLanguage.ENGLISH))
            assertEquals("Ship today", draft.text)
        }
    }

    @Test fun aPressThatSendsStopsListeningBeforeTheAnswerLeaves() {
        val voice = HeldVoice()
        var stopsWhenSent = -1
        show(voice, { ItemDraft(item.key, "go", "Fine") }, {}) { stopsWhenSent = voice.stops }
        compose.onNodeWithTag("decide").performScrollTo().performClick()
        compose.runOnIdle { assertEquals(1, stopsWhenSent) }
        compose.onNodeWithTag("comment").performScrollTo().performClick()
        compose.runOnIdle { assertEquals(2, stopsWhenSent) }
    }

    @Test fun aHostWithoutVoiceDrawsNoMicrophone() {
        show(null, { ItemDraft(item.key) }, {})
        compose.onNodeWithTag("answer-text").performScrollTo().assertExists()
        compose.onNodeWithTag("held-mic").assertDoesNotExist()
    }
}
