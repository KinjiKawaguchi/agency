package agency.android.app.desk

import agency.android.app.R
import agency.android.app.decisions.DecisionNotKept
import agency.android.app.decisions.OutboxUnavailable
import android.content.res.Configuration
import androidx.test.core.app.ApplicationProvider
import android.content.Context
import java.util.Locale
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class HostStorageWordsTest {
    @Test fun initialRetentionUsesTheSharedIPhoneSentenceWithoutClaimingLaterFailuresWereNotSent() {
        val context = ApplicationProvider.getApplicationContext<Context>()
        val japanese = context.createConfigurationContext(Configuration(context.resources.configuration).apply {
            setLocale(Locale.JAPANESE)
        })
        assertEquals("このアプリに決定を残せなかったため、送っていません。もう一度お試しください。",
            japanese.getString(R.string.problem_decision_not_kept))
        assertEquals("このアプリに残した決定を読み書きできませんでした。もう一度お試しください。",
            japanese.getString(R.string.problem_saved_decisions))
        val english = context.createConfigurationContext(Configuration(context.resources.configuration).apply {
            setLocale(Locale.ENGLISH)
        })
        assertEquals("The decision could not be kept in this app, so it was not sent. Try again.",
            english.getString(R.string.problem_decision_not_kept))
        assertEquals(HostProblem.DECISION_NOT_KEPT, hostProblem(DecisionNotKept()))
        assertEquals(HostProblem.SAVED_DECISIONS, hostProblem(OutboxUnavailable()))
    }
}
