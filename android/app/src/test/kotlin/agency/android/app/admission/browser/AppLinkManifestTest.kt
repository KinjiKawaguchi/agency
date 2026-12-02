package agency.android.app.admission.browser

import agency.android.app.BuildConfig
import android.content.ComponentName
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class AppLinkManifestTest {
    @Test fun mergedManifestClaimsOnlyTheExactHttpsCallbackAndDisablesItWhenUnset() {
        val app = RuntimeEnvironment.getApplication()
        val manager = app.packageManager
        val flags = PackageManager.MATCH_DISABLED_COMPONENTS or PackageManager.GET_RESOLVED_FILTER
        val name = SignInCallbackActivity::class.java.name
        val info = manager.getActivityInfo(ComponentName(app, name), flags)
        assertEquals(BuildConfig.APP_LINK_HOST.isNotEmpty(), info.enabled)
        assertTrue(info.exported)
        val host = BuildConfig.APP_LINK_HOST.ifEmpty { "example.invalid" }
        fun matches(url: String) = manager.queryIntentActivities(Intent(Intent.ACTION_VIEW, Uri.parse(url))
            .addCategory(Intent.CATEGORY_BROWSABLE), flags).filter { it.activityInfo.name == name }
        val accepted = matches("https://$host/app/callback#code=fixture&state=fixture")
        assertEquals(1, accepted.size)
        val filter = accepted.single().filter
        assertEquals(true, filter.javaClass.getMethod("getAutoVerify").invoke(filter))
        for (url in listOf("http://$host/app/callback", "https://other.example.test/app/callback",
            "https://$host/app/handoff", "https://$host/app/callback/", "https://$host/app/callback/child")) {
            assertTrue(matches(url).isEmpty())
        }
    }
}
