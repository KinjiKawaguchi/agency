package agency.android.inbox.item.explanation

import agency.android.client.inbox.explanation.Part
import agency.android.inbox.LocalInboxMockBorderColor
import android.content.Context
import android.webkit.WebView
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalInspectionMode
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView

/** The enclosing first post attributes every part to its author, including this bounded frame. */
@Composable
internal fun MockView(part: Part.Mock,
    createView: (Context, String, () -> Unit) -> WebView? = ::createMockWebView) {
    PartHeading(part.title)
    key(part) { MockFrame(part, createView) }
}

@Composable
private fun MockFrame(part: Part.Mock, createView: (Context, String, () -> Unit) -> WebView?) {
    val context = LocalContext.current
    val preview = LocalInspectionMode.current
    var failed by remember { mutableStateOf(false) }
    val view = remember {
        if (preview) null else createView(context, part.html) { failed = true }
    }
    val release = remember(view) {
        var released = false
        { if (!released) { released = true; view?.stopLoading(); view?.destroy() }; Unit }
    }
    DisposableEffect(view) { onDispose(release) }
    SideEffect { if (failed) release() }
    // Keep the embedded renderer inside its own layer as well as its layout bounds.
    Box(Modifier.fillMaxWidth().height(320.dp).clipToBounds().border(1.dp, LocalInboxMockBorderColor.current)
        .testTag("explanation-mock")) {
        if (view == null || failed) Text(part.fallback,
            Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(12.dp).testTag("mock-fallback"),
            style = MaterialTheme.typography.bodyMedium)
        else AndroidView(factory = { view }, modifier = Modifier.fillMaxSize().semantics {
            contentDescription = part.fallback
        }.testTag("mock-page"))
    }
}
