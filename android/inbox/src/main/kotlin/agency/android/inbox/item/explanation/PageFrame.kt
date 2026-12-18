package agency.android.inbox.item.explanation

import agency.android.client.inbox.explanation.RequestPage
import agency.android.inbox.InboxWords
import agency.android.inbox.LocalInboxMockBorderColor
import agency.android.inbox.item.explanation.page.LIBRARIES_WAIT_MS
import agency.android.inbox.item.explanation.page.LibrarySource
import agency.android.inbox.item.explanation.page.PageContent
import agency.android.inbox.item.explanation.page.PageLauncher
import agency.android.inbox.item.explanation.page.PageNews
import agency.android.inbox.item.explanation.page.PagePhase
import agency.android.inbox.item.explanation.page.PageRun
import agency.android.inbox.item.explanation.page.SessionPageLauncher
import agency.android.inbox.item.explanation.page.libraryRefsOf
import agency.android.inbox.item.explanation.page.loadLibrariesWithin
import agency.android.inbox.item.explanation.page.noteKeyOf
import agency.android.inbox.item.explanation.page.secondsUntilReload
import android.os.SystemClock
import android.view.SurfaceView
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalInspectionMode
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import java.util.concurrent.Executors
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext

// A request's page (docs/protocol.md, "Request pages"), as the web's `PageFrame` draws it: the author's name over a frame, the page drawn by the host process into the frame, and, where the
// page is not drawn or was ended, the words that say what it shows, with the way to load it again. The frame has its full height from the start and says it is drawing inside it, so that
// nothing below it moves when the page is drawn; a touch that starts on the page is the page's and the list scrolls from outside the frame.

private val FRAME_HEIGHT = 340.dp
private val FRAME_HEIGHT_WIDE = 420.dp

/** How often the clock is read while a page is shown: often enough for the five seconds of silence and the seconds of the countdown. */
private const val TICK_MS = 500L

/** A request's page. A page that is replaced is drawn by a new frame: the host takes one page once. What the relay says of the drawn page goes to [onNews]. */
@Composable
internal fun PageFrame(page: RequestPage, author: String, words: InboxWords, wide: Boolean, libraries: PageLibraryReader?,
    launcher: PageLauncher = SessionPageLauncher(LocalContext.current), clock: () -> Long = SystemClock::elapsedRealtime, onNews: (PageNews) -> Unit = {}) {
    val title = words.text("explanation.page", "author" to author)
    if (LocalInspectionMode.current) return PageWords(title, words.text("explanation.pageNotDrawn"), page.fallback, null)
    key(page) {
        var attempt by remember { mutableIntStateOf(0) }
        key(attempt) { PageAttempt(page, title, words, wide, libraries, PageStarter(launcher, clock, onNews)) { attempt += 1 } }
    }
}

/** How a page is started and followed: the launcher, the clock, and where the relay's words about the drawn page go. */
private class PageStarter(val launcher: PageLauncher, val clock: () -> Long, val onNews: (PageNews) -> Unit)

/** One load of the page: the libraries are had, the page is sent, and the run is followed until it is over. */
@Composable
private fun PageAttempt(page: RequestPage, title: String, words: InboxWords, wide: Boolean, libraries: PageLibraryReader?,
    starter: PageStarter, onAgain: () -> Unit) {
    val clock = starter.clock
    val startedAt = remember { clock() }
    val run = remember { mutableStateOf<PageRun?>(null) }
    val phase = run.value?.phase
    if (phase is PagePhase.Ended || phase == PagePhase.Refused) {
        val again = if (phase is PagePhase.Ended) PageAgain(words, startedAt, clock, onAgain) else null
        return PageWords(title, words.text(checkNotNull(noteKeyOf(phase))), page.fallback, again)
    }
    PageDrawing(page, title, words, wide, libraries, starter, run)
}

/** The way to load a page again: counted from the start of the attempt that ended. */
internal class PageAgain(val words: InboxWords, val startedAt: Long, val clock: () -> Long, val onAgain: () -> Unit)

@Composable
private fun PageDrawing(page: RequestPage, title: String, words: InboxWords, wide: Boolean, libraries: PageLibraryReader?,
    starter: PageStarter, run: MutableState<PageRun?>) {
    val clock = starter.clock
    val content = rememberPageContent(page, libraries)
    var surface by remember { mutableStateOf<SurfaceView?>(null) }
    var size by remember { mutableStateOf(IntSize.Zero) }
    val launched = remember { LaunchedPage() }
    DisposableEffect(Unit) { onDispose(launched::close) }
    // The time the page has to be drawn in starts when it can be asked for, not when the frame has a size: a frame that never gets one ends as slow.
    LaunchedEffect(content, surface, size) {
        val target = surface
        if (content == null || target == null || run.value?.isFinished == true) return@LaunchedEffect
        if (run.value == null) run.value = PageRun.starting(clock())
        if (size.width <= 0 || size.height <= 0 || launched.isLaunched) return@LaunchedEffect
        launched.handle = starter.launcher.launch(target, content,
            { word -> run.value = run.value?.after(word, clock()) },
            starter.onNews,
            { reason -> run.value = run.value?.endedBy(reason) })
        launched.isLaunched = true
    }
    LaunchedEffect(run.value != null) {
        while (true) {
            delay(TICK_MS)
            val next = run.value?.at(clock()) ?: continue
            run.value = next
            if (next.isFinished) break
        }
    }
    PageDrawingView(title, words, wide, isDrawn = run.value?.phase == PagePhase.Running, onSurface = { surface = it }, onSize = { size = it })
}

/** The title over the frame the page is drawn into; until the page is drawn the frame says it is drawing. The surface and its size are given to the screen that starts the page. */
@Composable
internal fun PageDrawingView(title: String, words: InboxWords, wide: Boolean, isDrawn: Boolean, onSurface: (SurfaceView) -> Unit = {}, onSize: (IntSize) -> Unit = {}) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        PartHeading(title)
        Box(Modifier.fillMaxWidth().height(if (wide) FRAME_HEIGHT_WIDE else FRAME_HEIGHT).clipToBounds()
            .border(1.dp, LocalInboxMockBorderColor.current).onSizeChanged(onSize).testTag("explanation-page")) {
            AndroidView(factory = { SurfaceView(it).also(onSurface) }, modifier = Modifier.fillMaxSize())
            if (!isDrawn) Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.surfaceVariant) {
                Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                    Text(words.text("explanation.pageDrawing"), Modifier.padding(16.dp).testTag("page-drawing").semantics { liveRegion = LiveRegionMode.Polite },
                        style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
        }
    }
}

/** The page's libraries from the home node, within the one deadline all of them share; null until they are had. A node that gives none (or no reader) gives none. */
@Composable
private fun rememberPageContent(page: RequestPage, libraries: PageLibraryReader?): PageContent? {
    val executor = remember { Executors.newSingleThreadExecutor() }
    DisposableEffect(Unit) { onDispose { executor.shutdownNow() } }
    return produceState<PageContent?>(null, page, libraries) {
        val had = if (libraries == null) emptyList() else withContext(Dispatchers.IO) {
            loadLibrariesWithin(libraryRefsOf(page.html), LibrarySource(libraries::bytesOf), executor, LIBRARIES_WAIT_MS)
        }
        value = PageContent(page.html, page.fallback, had)
    }.value
}

/** What ends the page that was started: the session of the host, or nothing yet. */
private class LaunchedPage {
    var handle: AutoCloseable? = null
    var isLaunched = false

    fun close() {
        handle?.close()
        handle = null
    }
}

/** The words that stand where the page is not drawn, with the way to load it again where the page was ended. */
@Composable
internal fun PageWords(title: String, note: String, fallback: String, again: PageAgain?) {
    Column(Modifier.fillMaxWidth().testTag("explanation-page-words"), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        PartHeading(title)
        Text(note, Modifier.testTag("page-note"), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        ExplanationText(fallback, modifier = Modifier.testTag("page-fallback"), style = MaterialTheme.typography.bodyMedium)
        if (again != null) PageAgainButton(again)
    }
}

@Composable
private fun PageAgainButton(again: PageAgain) {
    var now by remember { mutableLongStateOf(again.clock()) }
    val secondsLeft = secondsUntilReload(again.startedAt, now)
    LaunchedEffect(secondsLeft > 0) {
        while (secondsUntilReload(again.startedAt, now) > 0) {
            delay(TICK_MS)
            now = again.clock()
        }
    }
    OutlinedButton(again.onAgain, Modifier.testTag("page-load-again"), enabled = secondsLeft == 0) {
        // The count is the only place that says when the page can be loaded again: it reads like the note above it, not like a disabled label.
        if (secondsLeft > 0) Text(again.words.text("explanation.pageLoadAgainIn", "seconds" to secondsLeft), color = MaterialTheme.colorScheme.onSurfaceVariant)
        else Text(again.words.text("explanation.pageLoadAgain"))
    }
}
