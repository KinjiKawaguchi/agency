package agency.android.app.organization

import agency.android.app.admission.browser.AdmittedHomeNode
import agency.android.app.admission.credentials.*
import agency.android.app.enrollment.AccountChanged
import agency.android.client.node.*
import org.junit.Assert.*
import org.junit.Test

class OrganizationSessionTest {
    private val address = NodeAddress.parse("https://example.test")
    private val store = MemoryCredentials()
    private val lifecycle = CredentialLifecycle(store)
    private val home = AdmittedHomeNode(lifecycle.begin(address), lifecycle, "alice")
    private val credential = KeptCredential(address, "alice", "fixture.token")
    private fun node() = OrganizationNode(OrganizationSource("Unit"))

    @Test fun successfulInstallAndRestorePublishNewReadSessions() {
        val initial = home.organizationSession.value
        home.install(node(), credential)
        val installed = home.organizationSession.value
        assertNotSame(initial, installed)
        home.restore(node())
        assertNotSame(installed, home.organizationSession.value)
    }

    @Test fun rejectedAccountOrFailedRetentionDoesNotPublishAnInstallation() {
        home.install(node(), credential)
        val session = home.organizationSession.value
        assertThrows(AccountChanged::class.java) { home.install(node(), KeptCredential(address, "bob", "fixture.token")) }
        assertSame(session, home.organizationSession.value)
        store.failWrite = true
        assertThrows(CredentialUnavailable::class.java) { home.install(node(), credential) }
        assertSame(session, home.organizationSession.value)
    }
}
