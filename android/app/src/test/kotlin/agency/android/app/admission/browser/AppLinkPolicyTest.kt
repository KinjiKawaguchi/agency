package agency.android.app.admission.browser

import agency.android.client.node.NodeAddress
import android.content.ComponentName
import android.content.Intent
import android.content.pm.verify.domain.DomainVerificationUserState
import java.util.UUID
import android.os.UserHandle
import android.os.Process
import android.net.Uri
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class AppLinkPolicyTest {
    private val address = NodeAddress.parse("https://example.test")
    private val callback = "https://example.test/app/callback#code=fixture&state=fixture"
    private val policy = AppLinkPolicy("example.test") { true }

    @Test fun actionViewForTheVerifiedHostAndActiveAttemptReachesTheExchange() {
        val intent = Intent(Intent.ACTION_VIEW, Uri.parse(callback))
        assertEquals(callback, policy.callback(intent, address) { it == callback })
    }

    @Test fun explicitNonViewIntentsAreRejectedBeforeLookingAtTheAttempt() {
        val explicit = Intent(Intent.ACTION_SEND, Uri.parse(callback))
            .setComponent(ComponentName("fixture.app", "fixture.app.Callback"))
        assertNull(policy.callback(explicit, address) { error("Must not inspect or redeem") })
        assertNull(policy.callback(Intent(), address) { error("Must not inspect or redeem") })
    }

    @Test fun anExplicitViewWithAnUnrelatedStateCannotTriggerRedemption() {
        val explicit = Intent(Intent.ACTION_VIEW, Uri.parse(callback.replace("state=fixture", "state=unrelated")))
            .setComponent(ComponentName("fixture.app", "fixture.app.Callback"))
        assertNull(policy.callback(explicit, address) { it == callback })
    }

    @Test fun unverifiedDisabledAndOtherHostsAreRefused() {
        for (candidate in listOf(AppLinkPolicy("example.test") { false }, AppLinkPolicy("") { true },
            AppLinkPolicy("other.example.test") { true })) {
            assertFalse(candidate.allows(address))
            assertNull(candidate.callback(Intent(Intent.ACTION_VIEW, Uri.parse(callback)), address) { error("No exchange") })
        }
        assertFalse(policy.allows(NodeAddress.parse("http://127.0.0.1:4700")))
        assertFalse(policy.allows(NodeAddress.parse("https://example.test:8443")))
    }

    @Test fun onlySystemVerifiedAndEnabledAssociationsQualify() {
        fun state(allowed: Boolean, status: Int) = DomainVerificationUserState::class.java
            .getDeclaredConstructor(UUID::class.java, String::class.java, UserHandle::class.java, Boolean::class.javaPrimitiveType, Map::class.java)
            .newInstance(UUID.randomUUID(), "fixture.app", Process.myUserHandle(), allowed, mapOf("example.test" to status))
        assertTrue(verifiedHost(state(true, DomainVerificationUserState.DOMAIN_STATE_VERIFIED), "example.test"))
        assertFalse(verifiedHost(state(false, DomainVerificationUserState.DOMAIN_STATE_VERIFIED), "example.test"))
        assertFalse(verifiedHost(state(true, DomainVerificationUserState.DOMAIN_STATE_SELECTED), "example.test"))
        assertFalse(verifiedHost(state(true, DomainVerificationUserState.DOMAIN_STATE_NONE), "example.test"))
        assertFalse(verifiedHost(state(true, DomainVerificationUserState.DOMAIN_STATE_VERIFIED), "other.example.test"))
        assertFalse(verifiedHost(null, "example.test"))
    }

    @Test fun handoffUsesTheSystemBrowserSelectorAndCarriesOnlyItsUrl() {
        val intent = browserHandoff("https://example.test/app/handoff?state=fixture")
        assertEquals(Intent.ACTION_VIEW, intent.action)
        assertEquals("https://example.test/app/handoff?state=fixture", intent.dataString)
        assertEquals(Intent.ACTION_MAIN, intent.selector!!.action)
        assertTrue(intent.selector!!.hasCategory(Intent.CATEGORY_APP_BROWSER))
        assertNull(intent.extras)
    }
}
