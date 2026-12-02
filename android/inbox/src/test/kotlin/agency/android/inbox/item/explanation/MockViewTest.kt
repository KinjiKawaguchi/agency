package agency.android.inbox.item.explanation

import agency.android.client.inbox.explanation.Part
import agency.android.client.inbox.explanation.Background
import agency.android.client.inbox.explanation.Explanation
import agency.android.client.inbox.explanation.readExplanation
import agency.android.inbox.InboxTheme
import agency.android.inbox.InboxWords
import android.webkit.WebView
import android.graphics.Bitmap
import android.graphics.Canvas
import android.view.View
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.platform.LocalInspectionMode
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.Json
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class MockViewTest {
    @get:Rule val compose = createComposeRule()
    private val part = Part.Mock("A mock", "<h1>A mock</h1>", "The design in words.")

    @Test fun theAuthorHeadingPrecedesTheTitleAndFrameInBothLanguages() {
        var language by mutableStateOf("en")
        val explanation = Explanation("", Background("", "", "", emptyList()), listOf(part))
        compose.setContent { InboxTheme {
            CompositionLocalProvider(LocalInspectionMode provides true) {
                ExplanationView(explanation, "Alex", InboxWords.forLanguage(language), false)
            }
        } }
        for ((locale, label) in listOf("en" to "Alex’s mock", "ja" to "Alex のモック")) {
            compose.runOnIdle { language = locale }
            val heading = compose.onNodeWithText(label).assertIsDisplayed().fetchSemanticsNode().boundsInRoot
            val title = compose.onNodeWithText(part.title).fetchSemanticsNode().boundsInRoot
            val frame = compose.onNodeWithTag("explanation-mock").fetchSemanticsNode().boundsInRoot
            assertTrue(heading.bottom <= title.top)
            assertTrue(title.bottom <= frame.top)
        }
    }

    @Test fun theDarkFrameUsesTheStrongBorderAndTheLightFrameKeepsItsHairline() {
        var dark by mutableStateOf(false)
        lateinit var root: View
        compose.setContent { InboxTheme(dark = dark) {
            root = LocalView.current
            Column { MockView(part) { _, _, _ -> null } }
        } }
        for ((theme, expected) in listOf(false to 0xFFDCDFE5.toInt(), true to 0xFF3A3E48.toInt())) {
            compose.runOnIdle { dark = theme }
            val bounds = compose.onNodeWithTag("explanation-mock").fetchSemanticsNode().boundsInRoot
            compose.runOnIdle {
                val bitmap = Bitmap.createBitmap(root.width, root.height, Bitmap.Config.ARGB_8888)
                root.draw(Canvas(bitmap))
                assertEquals(expected, bitmap.getPixel(bounds.center.x.toInt(), bounds.top.toInt()))
                bitmap.recycle()
            }
        }
    }

    @Test fun aLargePageKeepsTheSummaryBackgroundAndFiguresVisible() {
        val raw = """{"summary":"Choose a layout","background":{
            "about":"Two layouts are ready.","whyNow":"The review is today.",
            "ifNobodyDecides":"The current layout stays."},"parts":[
            {"type":"bars","title":"Review time","items":[{"label":"Compact","value":12}],"unit":" min"},
            {"type":"mock","title":"A mock","html":"<p>${"x".repeat(30_001)}</p>",
            "fallback":"The design in words."}]}"""
        assertTrue(raw.codePointCount(0, raw.length) > 30_000)
        val explanation = requireNotNull(readExplanation(Json.parseToJsonElement(raw), "Choose a layout"))
        compose.setContent { InboxTheme {
            CompositionLocalProvider(LocalInspectionMode provides true) {
                Column(Modifier.verticalScroll(rememberScrollState())) {
                    ExplanationView(explanation, "Alex", InboxWords.forLanguage("en"), false)
                }
            }
        } }
        for (text in listOf("Choose a layout", "Two layouts are ready.", "The review is today.",
            "The current layout stays.", "Review time", "Compact", "12 min"))
            compose.onNodeWithText(text).performScrollTo().assertIsDisplayed()
        compose.onNodeWithContentDescription("Compact: 12 min").performScrollTo().assertIsDisplayed()
        compose.onNodeWithTag("mock-fallback").performScrollTo().assertIsDisplayed()
    }

    @Test fun unstableMarkupDrawsTheFallbackInsteadOfAWebPage() {
        compose.setContent { InboxTheme { MockView(part.copy(html = "<plaintext>A design")) } }
        compose.onNodeWithTag("mock-fallback").assertTextEquals(part.fallback)
        compose.onNodeWithTag("mock-page").assertDoesNotExist()
    }

    @Test fun noWebViewDrawsTheFallbackInsideABoundedFrame() {
        compose.setContent { InboxTheme { MockView(part) { _, _, _ -> null } } }
        compose.onNodeWithText(part.title).assertExists()
        compose.onNodeWithTag("mock-fallback").assertTextEquals(part.fallback)
        compose.onNodeWithTag("explanation-mock").assertHeightIsEqualTo(320.dp)
        compose.onNodeWithTag("mock-page").assertDoesNotExist()
    }

    @Test fun failureReplacesThePageAndDisposesItWithoutLosingTheTitle() {
        var failPage: () -> Unit = {}
        var web: WebView? = null
        compose.setContent { InboxTheme { MockView(part) { context, html, failed ->
            failPage = failed
            createMockWebView(context, html, failed).also { web = it }
        } } }
        compose.onNodeWithContentDescription(part.fallback).assertExists()
        compose.onNodeWithTag("mock-fallback").assertDoesNotExist()
        compose.runOnIdle { failPage() }
        compose.onNodeWithTag("mock-page").assertDoesNotExist()
        compose.onNodeWithText(part.title).assertExists()
        compose.onNodeWithTag("mock-fallback").assertTextEquals(part.fallback)
        compose.runOnIdle { assertTrue(shadowOf(web!!).wasDestroyCalled()) }
    }

    @Test fun replacingAuthorHtmlCreatesANewSandboxAndDisposesTheOldOne() {
        var current by mutableStateOf(part)
        val views = mutableListOf<WebView>()
        compose.setContent { InboxTheme { MockView(current) { context, html, failed ->
            createMockWebView(context, html, failed)!!.also { views.add(it) }
        } } }
        compose.runOnIdle { current = part.copy(html = "<h1>Changed</h1>") }
        compose.runOnIdle {
            assertEquals(2, views.size)
            assertTrue(shadowOf(views.first()).wasDestroyCalled())
            assertTrue(shadowOf(views.last()).lastLoadDataWithBaseURL.data.contains("Changed"))
        }
    }
}
