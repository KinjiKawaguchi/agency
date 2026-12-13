package agency.android.organization.convergence

import agency.android.client.organization.*
import agency.android.client.organization.convergence.*
import agency.android.client.reading.*
import agency.android.inbox.InboxTheme
import agency.android.organization.*
import android.graphics.Bitmap
import android.graphics.Canvas
import android.view.View
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import java.io.File
import kotlin.coroutines.EmptyCoroutineContext
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** The section under an org's tree, drawn from made-up answers (agency#4289), offscreen and never in an app: light and dark, in Japanese and English. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "ja-w390dp-h844dp")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class ConvergenceCaptureTest {
    @get:Rule val compose = createComposeRule()

    @Test fun phoneLight() = capture("convergence-phone-light", ready = true)
    @Test @Config(qualifiers = "ja-w390dp-h844dp-night") fun phoneDark() = capture("convergence-phone-dark", ready = true)
    @Test @Config(qualifiers = "en-w390dp-h844dp") fun phoneEnglishLight() = capture("convergence-phone-en", ready = true)
    @Test @Config(qualifiers = "ja-w390dp-h844dp") fun loadingLight() = capture("convergence-loading-light", ready = false)

    /** The times of the answer are read against the clock of the run, so that the capture says the same whenever it is made. */
    private val tenMinutesAgo = java.time.Instant.now().minusSeconds(600).truncatedTo(java.time.temporal.ChronoUnit.SECONDS).toString()

    private fun capture(name: String, ready: Boolean) {
        val branch = OrganizationBranch(OrganizationRef("acme", "Acme"), Reading.Complete(ChartRead.Ready(chart("acme", listOf(unit("Product"))))))
        lateinit var view: View
        val never = java.util.concurrent.CountDownLatch(1)
        val source = ConvergenceReads { if (ready) ConvergenceRead.Ready(answer(since = tenMinutesAgo)) else { never.await(); ConvergenceRead.Denied } }
        compose.setContent { view = LocalView.current; InboxTheme {
            OrganizationTreeScreen(Reading.Complete(listOf(branch)), {}, null, convergence = source, reads = if (ready) EmptyCoroutineContext else kotlinx.coroutines.Dispatchers.IO)
        } }
        compose.onNodeWithTag(if (ready) "convergence-newest" else "convergence-loading").assertExists()
        save(view, name)
        never.countDown()
    }

    private fun save(view: View, name: String) {
        val directory = System.getProperty("agency.captures")?.let(::File) ?: return
        directory.mkdirs()
        compose.runOnIdle {
            val bitmap = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)
            view.draw(Canvas(bitmap))
            File(directory, "$name.png").outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
            bitmap.recycle()
        }
    }
}
