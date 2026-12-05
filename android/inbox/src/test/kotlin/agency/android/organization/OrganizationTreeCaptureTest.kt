package agency.android.organization

import agency.android.client.reading.*

import agency.android.client.organization.*
import agency.android.inbox.InboxTheme
import android.graphics.Bitmap
import android.graphics.Canvas
import android.view.View
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import java.io.File
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** Scroll captures need completed layout, which a static preview does not advance. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "ja-w390dp-h844dp")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class OrganizationTreeCaptureTest {
    @get:Rule val compose = createComposeRule()
    @Test fun deepLight() = captureTree(deep = true, dark = false)
    @Test @Config(qualifiers = "ja-w390dp-h844dp-night") fun deepDark() = captureTree(deep = true, dark = true)
    @Test fun broadLight() = captureTree(deep = false, dark = false)
    @Test @Config(qualifiers = "ja-w390dp-h844dp-night") fun broadDark() = captureTree(deep = false, dark = true)

    private fun captureTree(deep: Boolean, dark: Boolean) {
        val units = if (deep) (0 until 100).map {
            unit("unit-$it", if (it == 0) null else "unit-${it - 1}").copy(label = "調査の単位 ${it + 1}")
        } else listOf(unit("root").copy(label = "ものづくり")) + (0 until 300).map {
            unit("unit-$it", "root").copy(label = "担当する単位 ${it + 1}")
        }
        val branch = OrganizationBranch(OrganizationRef("acme", "Acme"),
            Reading.Complete(ChartRead.Ready(chart(units = units))))
        lateinit var view: View
        compose.setContent { view = LocalView.current; InboxTheme {
            OrganizationTreeScreen(Reading.Complete(listOf(branch)), {}, { _, _ -> })
        } }
        compose.onNodeWithTag("org-tree").performScrollToIndex(if (deep) 80 else 15)
        compose.waitForIdle()
        compose.onNodeWithTag("org-ancestors").assertExists()
        val actions = compose.onAllNodes(hasClickAction() and hasAnyAncestor(hasTestTag("org-ancestors")))
        actions.assertCountEquals(if (deep) 4 else 1)
        if (deep) {
            val labels = actions.fetchSemanticsNodes().drop(1).map {
                it.config[androidx.compose.ui.semantics.SemanticsProperties.Text].first().text.substringAfterLast(' ').toInt()
            }
            assertEquals(listOf(labels.first(), labels.first() + 1, labels.first() + 2), labels)
        } else compose.onNodeWithText("さらに 20 件を表示（残り 280）").assertExists()
        save(view, "organization-${if (deep) "deep" else "broad"}-${if (dark) "dark" else "light"}")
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
