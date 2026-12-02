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
    @Test fun unreadableSignInNamesUnlockRetryAndExplicitDisconnectInBothLanguages() {
        val context = ApplicationProvider.getApplicationContext<Context>()
        val expected = listOf(
            Locale.JAPANESE to listOf("このアプリに残したサインイン情報を使えません。画面のロックを解除して、もう一度読み込んでください。それでも使えない場合は、接続を切ってから、もう一度サインインしてください。", "接続を切っています…", "接続を切る"),
            Locale.ENGLISH to listOf("This app cannot use its kept sign-in. Unlock the screen and read it again. If it still cannot be used, disconnect and sign in again.", "Disconnecting…", "Disconnect"),
        )
        for ((locale, words) in expected) {
            val localized = context.createConfigurationContext(Configuration(context.resources.configuration).apply { setLocale(locale) })
            assertEquals(words, listOf(R.string.problem_kept_sign_in, R.string.disconnecting, R.string.disconnect_action).map(localized::getString))
        }
    }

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
