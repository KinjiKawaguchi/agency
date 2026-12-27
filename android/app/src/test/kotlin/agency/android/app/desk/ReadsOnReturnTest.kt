package agency.android.app.desk

import androidx.activity.ComponentActivity
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.lifecycle.Lifecycle
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class ReadsOnReturnTest {
    @get:Rule val compose = createAndroidComposeRule<ComponentActivity>()

    @Test fun readsOnceForEachTimeTheAppComesBackAndNotWhenItIsFirstShown() {
        var reads = 0
        compose.setContent { ReadsOnReturn { reads++ } }
        compose.runOnIdle { assertEquals(0, reads) }
        // Covered by something that does not take it away from the screen: nothing is read.
        compose.activityRule.scenario.moveToState(Lifecycle.State.STARTED)
        compose.activityRule.scenario.moveToState(Lifecycle.State.RESUMED)
        compose.runOnIdle { assertEquals(0, reads) }
        repeat(2) {
            compose.activityRule.scenario.moveToState(Lifecycle.State.CREATED)
            compose.activityRule.scenario.moveToState(Lifecycle.State.RESUMED)
        }
        compose.runOnIdle { assertEquals(2, reads) }
    }
}
