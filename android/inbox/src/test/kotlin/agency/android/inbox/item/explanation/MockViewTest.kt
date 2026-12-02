package agency.android.inbox.item.explanation

import agency.android.client.inbox.explanation.Part
import agency.android.inbox.InboxTheme
import android.webkit.WebView
import androidx.compose.runtime.*
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.unit.dp
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class MockViewTest {
    @get:Rule val compose = createComposeRule()
    private val part = Part.Mock("A mock", "<h1>A mock</h1>", "The design in words.")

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
