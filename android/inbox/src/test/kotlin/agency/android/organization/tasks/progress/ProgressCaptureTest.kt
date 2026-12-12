package agency.android.organization.tasks.progress

import agency.android.client.node.Failure
import agency.android.client.organization.progress.*
import agency.android.client.organization.tasks.*
import agency.android.inbox.InboxTheme
import agency.android.organization.OrganizationWords
import agency.android.organization.tasks.*
import android.graphics.Bitmap
import android.graphics.Canvas
import android.view.View
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.unit.dp
import java.io.File
import java.time.Instant
import java.util.concurrent.CountDownLatch
import kotlin.coroutines.EmptyCoroutineContext
import kotlinx.coroutines.Dispatchers
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** Captures of the bars for review (#3155): written under the build's captures, never compared or kept in the repository. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "ja-w390dp-h844dp")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class ProgressCaptureTest {
    @get:Rule val compose = createComposeRule()
    @Test fun phoneLight() = capture("ja", "phone-light", false)
    @Test @Config(qualifiers = "ja-w390dp-h844dp-night") fun phoneDark() = capture("ja", "phone-dark", true)
    @Test @Config(qualifiers = "ja-w1440dp-h900dp") fun wideLight() = capture("ja", "wide-light", false)
    @Test @Config(qualifiers = "en-w390dp-h844dp") fun englishPhone() = capture("en", "phone-en", false)
    @Test @Config(qualifiers = "en-w1440dp-h900dp-night") fun englishWideDark() = capture("en", "wide-en-dark", true)

    private fun capture(language: String, suffix: String, dark: Boolean) {
        val hold = CountDownLatch(1)
        var case by mutableStateOf("bars")
        lateinit var view: View
        compose.setContent {
            view = LocalView.current
            InboxTheme(dark) {
                Column(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.background).padding(24.dp)) {
                    key(case) {
                        val source = when (case) {
                            "loading" -> ProjectProgressReads { hold.await(); ProgressRead.Ready(answer(emptyList())) }
                            "failed" -> ProjectProgressReads { ProgressRead.Failed(Failure.TRANSPORT) }
                            "unread" -> ProjectProgressReads { ProgressRead.Ready(answer(listOf("app"), unread = true)) }
                            else -> ProjectProgressReads { ProgressRead.Ready(answer(emptyList())) }
                        }
                        ProjectsWithProgress(projects(language), chart(), true, listOf("app", "site"), source,
                            if (case == "loading") Dispatchers.IO else EmptyCoroutineContext, OrganizationWords.forLanguage(language))
                    }
                }
            }
        }
        try {
            for (next in listOf("bars", "picked", "loading", "failed", "unread")) {
                compose.runOnIdle { case = if (next == "picked") "bars" else next }
                compose.waitForIdle()
                if (next == "picked") compose.onAllNodes(hasClickAction() and hasContentDescription(if (language == "ja") "3〜5 時間前" else "3–5 hours ago", substring = true))[0].performClick()
                compose.waitForIdle()
                write(view, File(System.getProperty("agency.captures"), "unit-progress").apply { mkdirs() }, "$next-$suffix")
            }
        } finally { hold.countDown() }
    }

    private fun write(view: View, directory: File, name: String) = compose.runOnIdle {
        val bitmap = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)
        view.draw(Canvas(bitmap))
        File(directory, "$name.png").outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
        bitmap.recycle()
    }

    private companion object {
        const val NOW = "2026-11-24T12:00:00Z"
        fun ago(seconds: Long) = Instant.parse(NOW).minusSeconds(seconds).toString()
        /** The tasks of a project: `done` of them done, `open` not, so that its tasks bar has a size. */
        fun tasks(ref: String, done: Int, open: Int) =
            (1..done).map { TaskItem("$ref-d$it", "done $it", "done", null, null, emptyList()) } + (1..open).map { TaskItem("$ref-o$it", "open $it", "next", null, null, emptyList()) }
        fun project(team: String, ref: String, title: String, pulls: Int, done: Int = 0, open: Int = 0, priority: String? = null) = ListedProject(team, TaskProject(
            TaskItem(ref, title, "inProgress", priority, null, (1..pulls).map { TaskPull("acme/$team", it.toLong(), "change $it") }), tasks(ref, done, open)))
        fun projects(language: String) = if (language == "ja") listOf(project("app", "#10", "読みやすい画面", 2, 9, 5, "highest"),
            project("app", "#20", "検索の結果", 1, 4, 8, "high"), project("site", "#30", "サイトのページ", 0, 2, 3, "medium"), project("site", "#31", "問い合わせフォーム", 0))
            else listOf(project("app", "#10", "Readable screens", 2, 9, 5, "highest"), project("app", "#20", "Search results", 1, 4, 8, "high"),
            project("site", "#30", "Site pages", 0, 2, 3, "medium"), project("site", "#31", "Contact form", 0))
        fun answer(cut: List<String>, unread: Boolean = false) = ProjectsProgress("acme", NOW, listOf(1, 3, 5, 12, 24), listOf(
            ProjectProgress("app", "#10", listOf(2, 1, 3, 0, 1), ago(900), 3, listOf(1, 0, 2, 0, 0)),
            ProjectProgress("app", "#20", listOf(0, 0, 0, 4, 2), ago(7 * 3600), 4, listOf(0, 0, 0, 1, 3)),
            ProjectProgress("site", "#30", listOf(0, 1, 0, 0, 0), ago(5400), 0, listOf(0, 0, 0, 0, 0)),
        ).filter { !unread || it.team != "site" }, if (unread) listOf("site") else emptyList(), cut)
    }
}
