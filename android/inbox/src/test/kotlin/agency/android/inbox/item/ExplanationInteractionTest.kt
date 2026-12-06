package agency.android.inbox.item

import agency.android.client.inbox.*
import agency.android.client.inbox.explanation.*
import agency.android.inbox.*
import agency.android.inbox.item.explanation.ExplanationView
import android.graphics.Bitmap
import android.graphics.Canvas
import android.view.View
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.Surface
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.height
import androidx.compose.ui.unit.width
import java.io.File
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

internal fun richItem(): RequestItem {
    val sample = Json { ignoreUnknownKeys = true }.decodeFromString<Request>(File(System.getProperty("agency.fixtures"), "request-explanation.sample.json").readText())
    val item = fixtureItem()
    return item.copy(request = sample.copy(id = item.key.request))
}

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class ExplanationInteractionTest {
    @get:Rule val compose = createComposeRule()

    @Test fun explanationStaysInTheAuthorPostAndNeverControlsTheDecision() {
        var item by mutableStateOf(richItem())
        val parts = item.request.explanation!!.jsonObject.getValue("parts").jsonArray
        val changed = parts.map { part -> if (part.jsonObject["type"] == JsonPrimitive("table"))
            JsonObject(part.jsonObject + ("recommended" to JsonPrimitive(2))) else part }
        item = item.copy(request = item.request.copy(explanation = JsonObject(item.request.explanation!!.jsonObject + ("parts" to JsonArray(changed)))))
        compose.setContent { InboxTheme { InboxItemScreen(item, ItemDraft(item.key), false, {}, {}, {}, {}, {}) } }
        compose.onNodeWithTag("option:approve").assertIsNotSelected().assert(hasText(InboxWords.forLanguage("en").text("box.recommended")))
        compose.onNodeWithTag("option:reject").assertIsNotSelected().assert(!hasText(InboxWords.forLanguage("en").text("box.recommended")))
        compose.onNodeWithTag("item-scroll").performScrollToNode(hasTestTag("first-explanation"))
        compose.onNodeWithTag("rich-explanation").assert(hasAnyAncestor(hasTestTag("first-explanation")))
        compose.onNodeWithText("61.2%").assertExists()
        compose.onNodeWithTag("rich-explanation").onChildren().fetchSemanticsNodes().forEach {
            assertFalse(it.config.contains(SemanticsActions.OnClick))
        }
        compose.runOnIdle { item = item.copy(request = item.request.copy(explanation = JsonPrimitive("malformed"))) }
        compose.onNodeWithTag("rich-explanation").assertDoesNotExist()
        compose.onNodeWithText(item.request.context).assertExists()
    }

    @Test fun emptyMembersLoseHeadingsAndSourcesLinkOnlyWebUrls() {
        val explanation = Explanation("", Background("", "", "", emptyList()), listOf(
            Part.Source("https://example.com +1 555 0100 <b>read</b> [source](https://example.com)")))
        compose.setContent { InboxTheme { ExplanationView(explanation, "Writer", InboxWords.forLanguage("en"), false) } }
        compose.onNodeWithText("Background").assertDoesNotExist()
        val source = compose.onNodeWithTag("explanation-source").fetchSemanticsNode()
        val text = source.config[SemanticsProperties.Text].single()
        // The raw address is a link; a Markdown link stays as it was written, its target in sight (as on Apple and the web).
        assertEquals("https://example.com", text.getStringAnnotations("explanation-url", 0, text.length).single().item)
        assertTrue(text.text.contains("[source](https://example.com)"))
        assertFalse(source.config.contains(SemanticsActions.OnClick))
    }

    @Test fun explanationTextTakesTheThemesContentColourInTheDarkTheme() {
        val explanation = Explanation("A summary", Background("The web client epic holds the release.", "", "", emptyList()),
            listOf(Part.Text("A part", "Plain words https://example.com"), Part.Source("Read https://example.com")))
        var content = Color.Unspecified
        compose.setContent { InboxTheme(dark = true) { Surface {
            content = LocalContentColor.current
            ExplanationView(explanation, "Writer", InboxWords.forLanguage("en"), false)
        } } }
        for (words in listOf("The web client epic holds the release.", "Plain words https://example.com", "Read https://example.com")) {
            val layouts = mutableListOf<TextLayoutResult>()
            compose.onNodeWithText(words).performSemanticsAction(SemanticsActions.GetTextLayoutResult) { it(layouts) }
            val color = layouts.single().layoutInput.style.color
            assertNotEquals(words, Color.Black, color)
            assertEquals(words, content, color)
        }
    }

    @Test fun explanationOnlyMatchesHaveAVisibleFirstPostExcerptAndUseAllConditions() {
        val item = richItem()
        val snapshot = fixtureInbox().let { it.copy(teams = it.teams.map { team ->
            team.copy(view = team.view.copy(requests = listOf(item.request)), mine = listOf(item.request.id))
        }) }
        val entry = snapshot.entries().first { it.request != null }
        val conditions = InboxConditions(query = "61.2%", places = setOf("acme/app"), authors = setOf(entry.author!!))
        assertTrue(conditions.matches(entry))
        val hit = searchHit(entry, conditions.query, InboxWords.forLanguage("en"))!!
        assertTrue(hit.text.contains("61.2%"))
        assertEquals(InboxWords.forLanguage("en").text("card.hitFirst"), hit.label)
        assertFalse(conditions.copy(places = setOf("elsewhere")).matches(entry))
        assertFalse(conditions.copy(kind = InboxGroup.SIGNATURES).matches(entry))
        assertFalse(conditions.matches(entry.copy(request = item.request.copy(explanation = null))))
    }

    @Test @Config(qualifiers = "en-w390dp-h2600dp") fun phoneLightCatalog() = catalog(false, false, "phone-light")
    @Test @Config(qualifiers = "ja-w390dp-h2600dp-night") fun phoneDarkCatalog() = catalog(false, true, "phone-dark")
    @Test @Config(qualifiers = "en-w560dp-h2300dp") fun wideLightCatalog() = catalog(true, false, "wide-light")
    @Test @Config(qualifiers = "ja-w560dp-h2300dp-night") fun wideDarkCatalog() = catalog(true, true, "wide-dark")

    private fun catalog(wide: Boolean, dark: Boolean, name: String) {
        val item = richItem()
        val explanation = readExplanation(item.request.explanation, item.request.context)!!
        var view: View? = null
        compose.setContent {
            val current = LocalView.current
            SideEffect { view = current }
            InboxTheme(dark = dark) { Surface {
                Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp)) {
                    ItemPost(PostFeed(item, false, InboxWords.forLanguage("en")).first,
                        InboxWords.forLanguage(if (dark) "ja" else "en"), explanation = explanation, wide = wide)
                }
            } }
        }
        val bars = compose.onNodeWithText("Weekly usage of the last four weeks (%)").getUnclippedBoundsInRoot()
        val checklist = compose.onNodeWithText("Before the agent starts").getUnclippedBoundsInRoot()
        if (wide) { assertEquals(bars.top, checklist.top); assertTrue(bars.left < checklist.left) }
        else assertTrue(bars.top < checklist.top)
        assertCatalogLayout(wide, InboxWords.forLanguage(if (dark) "ja" else "en"))
        compose.onNodeWithText("The board's forecast of Nov 24 and the usage report of the same day.").assertIsDisplayed()
        capture(checkNotNull(view), name)
    }

    private fun assertCatalogLayout(wide: Boolean, words: InboxWords) {
        val terms = compose.onNodeWithText(words.text("explanation.terms")).getUnclippedBoundsInRoot()
        val about = compose.onNodeWithText(words.text("explanation.about")).getUnclippedBoundsInRoot()
        val heading = compose.onNodeWithText(words.text("explanation.background")).getUnclippedBoundsInRoot()
        assertEquals(about.height, terms.height)
        assertTrue(terms.height < heading.height)
        val label = compose.onAllNodesWithText("Epic done")[0].getUnclippedBoundsInRoot()
        val value = compose.onNodeWithText("Dec 1 ${words.text("explanation.deltaTo")} Nov 27").getUnclippedBoundsInRoot()
        if (wide) {
            assertEquals(label.top, value.top)
            assertTrue(label.right < value.left)
        } else {
            assertTrue(label.bottom <= value.top)
            val layouts = mutableListOf<androidx.compose.ui.text.TextLayoutResult>()
            compose.onAllNodesWithText(words.text("explanation.effectBetter"))[0]
                .performSemanticsAction(SemanticsActions.GetTextLayoutResult) { it(layouts) }
            assertEquals(1, layouts.single().lineCount)
        }
        if (wide) {
            val body = compose.onNodeWithTag("rich-explanation").getUnclippedBoundsInRoot()
            val table = compose.onNodeWithTag("explanation-table").getUnclippedBoundsInRoot()
            assertTrue(kotlin.math.abs(body.width.value - table.width.value) < 1f)
        } else {
            compose.onNodeWithTag("explanation-table").performTouchInput { swipeLeft() }
            compose.onNodeWithText("Reject").assertIsDisplayed()
        }
    }

    private fun capture(view: View, name: String) {
        val directory = System.getProperty("agency.captures")?.let(::File) ?: return
        directory.mkdirs()
        compose.runOnIdle {
            val bitmap = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)
            view.draw(Canvas(bitmap))
            File(directory, "explanation-$name.png").outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
            bitmap.recycle()
        }
    }
}
