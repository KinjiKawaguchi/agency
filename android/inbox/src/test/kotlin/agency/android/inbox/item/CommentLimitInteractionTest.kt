package agency.android.inbox.item

import agency.android.inbox.InboxTheme
import agency.android.inbox.InboxWords
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.text.TextLayoutResult
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class CommentLimitInteractionTest {
    @get:Rule val compose = createComposeRule()
    private val item = fixtureItem()

    @Test fun editingPastTheLimitExplainsBothHeldActionsAndClearsAtTheBoundary() {
        var draft by mutableStateOf(ItemDraft(item.key, "go", "a".repeat(3999) + "😀"))
        var sent = emptyList<ItemResponse>()
        compose.setContent { InboxTheme {
            Column(Modifier.verticalScroll(rememberScrollState())) {
                ItemDecideBox(item, draft, true, InboxWords.forLanguage("en"), { draft = it }, { sent = sent + it })
            }
        } }
        compose.onNodeWithTag("comment-limit").assertDoesNotExist()
        compose.onNodeWithTag("decide").performScrollTo().assertIsEnabled()
        compose.onNodeWithTag("comment").performScrollTo().assertIsEnabled()
        compose.onNodeWithTag("answer-text").performScrollTo().performTextReplacement(draft.text + "😀")
        val warning = "A comment is at most 4,000 characters. It is over by 1."
        compose.onNodeWithTag("comment-limit").performScrollTo().assertTextEquals(warning).assertIsDisplayed()
        compose.onNodeWithTag("answer-text").assert(SemanticsMatcher.expectValue(SemanticsProperties.Error, warning))
        compose.onNodeWithTag("decide").performScrollTo().assertIsNotEnabled().performClick()
        compose.onNodeWithTag("comment").performScrollTo().assertIsNotEnabled().performClick()
        compose.runOnIdle { assertTrue(sent.isEmpty()) }
        val trimmed = "😀".repeat(4000)
        compose.onNodeWithTag("answer-text").performScrollTo().performTextReplacement(" \u0085$trimmed\n")
        compose.onNodeWithTag("comment-limit").assertDoesNotExist()
        compose.onNodeWithTag("answer-text").assert(SemanticsMatcher.keyNotDefined(SemanticsProperties.Error))
        compose.onNodeWithTag("decide").performScrollTo().assertIsEnabled().performClick()
        compose.onNodeWithTag("comment").performScrollTo().assertIsEnabled().performClick()
        compose.runOnIdle { assertEquals(listOf("go", null), sent.map { it.choice }); assertTrue(sent.all { it.text == trimmed }) }
    }

    @Test @Config(qualifiers = "ja-w390dp-h844dp")
    fun japaneseExcessUsesGroupedNumbersAndWarningInkInBothThemes() {
        var dark by mutableStateOf(false)
        compose.setContent { InboxTheme(dark) {
            Column(Modifier.verticalScroll(rememberScrollState())) {
                ItemDecideBox(item, ItemDraft(item.key, "go", "あ".repeat(5204)), true, InboxWords.forLanguage("ja"), {}, {})
            }
        } }
        for ((night, color) in listOf(false to Color(0xFFA8690A), true to Color(0xFFE0A23C))) {
            compose.runOnIdle { dark = night }
            val line = compose.onNodeWithTag("comment-limit").performScrollTo()
                .assertTextEquals("コメントは 4,000 文字までです。1,204 文字超えています。")
            val layouts = mutableListOf<TextLayoutResult>()
            line.performSemanticsAction(androidx.compose.ui.semantics.SemanticsActions.GetTextLayoutResult) { it(layouts) }
            assertEquals(color, layouts.single().layoutInput.style.color)
            assertTrue(compose.onNodeWithTag("answer-text").getUnclippedBoundsInRoot().bottom <= line.getUnclippedBoundsInRoot().top)
        }
    }
}
