package agency.android.organization.goal

import agency.android.client.organization.outcomes.*
import agency.android.inbox.InboxTheme
import agency.android.organization.outcomes.KpiCourse
import androidx.compose.runtime.*
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class KpiCourseCriteriaTest {
    @get:Rule val compose = createComposeRule()
    @Test fun aNegativeCourseUsesDatedValuesAndAGapSaysNoNumber() {
        var series by mutableStateOf(KpiSeries(kpi("sales"), listOf(KpiPoint("2026-11-28", -2.5), KpiPoint("2026-11-30", 0.0))))
        compose.setContent { InboxTheme { KpiCourse(series, "2026-11-30", 3, "en") } }
        compose.onNodeWithContentDescription("Numbers").assertExists()
        compose.onNodeWithText("-2.5").assertExists()
        compose.onNodeWithContentDescription("sales, over the period").assertDoesNotExist()
        compose.runOnIdle { series = series.copy(points = series.points.map { it.copy(value = kotlin.math.abs(it.value)) }) }
        compose.onNodeWithContentDescription("sales, over the period").assertExists()
        compose.onNodeWithContentDescription("Nov 30: 0").performSemanticsAction(SemanticsActions.SetProgress) { it(1f) }
        compose.onNodeWithText("Nov 29: No number").assertExists()
    }
}
