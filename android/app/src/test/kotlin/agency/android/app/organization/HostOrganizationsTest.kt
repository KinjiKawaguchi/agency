package agency.android.app.organization

import agency.android.app.admission.browser.AdmittedHomeNode
import agency.android.app.admission.credentials.*
import agency.android.app.desk.HostOrganizations
import agency.android.client.node.NodeAddress
import agency.android.client.organization.ChartRead
import agency.android.inbox.InboxTheme
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class HostOrganizationsTest {
    @get:Rule val compose = createComposeRule()
    private val address = NodeAddress.parse("https://example.test")
    private val lifecycle = CredentialLifecycle(MemoryCredentials())
    private val lease = lifecycle.begin(address)
    private val home = AdmittedHomeNode(lease, lifecycle, "alice")
    private val credential = KeptCredential(address, "alice", "fixture.token")

    @Test fun installingAnotherDelegateUnderTheSameLeaseRediscoversItsChart() {
        val first = OrganizationNode(OrganizationSource("First unit"))
        home.install(first, credential)
        show()
        visible("First unit")
        val fresh = OrganizationNode(OrganizationSource("Renewed unit"))
        compose.runOnIdle { home.install(fresh, credential) }
        visible("Renewed unit")
        assertSame(lease, home.lease)
        assertEquals(1, first.discoveries.get())
        assertEquals(1, fresh.discoveries.get())
        compose.onNodeWithText("First unit").assertDoesNotExist()
    }

    @Test fun restoredDelegateDoesNotKeepThePreviousOrganizationDenial() {
        val denied = OrganizationSource("Denied unit").apply { answer = { ChartRead.Denied } }
        home.restore(OrganizationNode(denied))
        show()
        compose.waitUntil(5_000) {
            denied.reads.get() == 1 && compose.onAllNodesWithTag("org-tree").fetchSemanticsNodes().size == 1 &&
                compose.onAllNodesWithText("Acme").fetchSemanticsNodes().isEmpty()
        }
        val fresh = OrganizationNode(OrganizationSource("Allowed unit"))
        compose.runOnIdle { home.restore(fresh) }
        visible("Allowed unit")
        compose.onNodeWithText("Nothing yet").assertDoesNotExist()
        assertEquals(1, fresh.discoveries.get())
    }

    @Test fun lateOldChartCannotReplaceTheRenewedTree() = lateCompletion(false)

    @Test fun lateOldDenialCannotHideTheRenewedTree() = lateCompletion(true)

    private fun lateCompletion(denied: Boolean) {
        val entered = CountDownLatch(1)
        val release = CountDownLatch(1)
        val finished = CountDownLatch(1)
        val old = OrganizationSource("Old unit")
        val oldAnswer = old.answer
        old.answer = {
            entered.countDown()
            try { check(release.await(10, TimeUnit.SECONDS)); if (denied) ChartRead.Denied else oldAnswer() }
            finally { finished.countDown() }
        }
        home.restore(OrganizationNode(old))
        // This read is held on a thread of its own until the screen has moved on.
        show(kotlinx.coroutines.Dispatchers.IO)
        try {
            assertTrue(entered.await(5, TimeUnit.SECONDS))
            compose.runOnIdle { home.install(OrganizationNode(OrganizationSource("Current unit")), credential) }
            visible("Current unit")
            // A held read ends on its own thread, where the test rule applies the pending changes: release it on a settled screen.
            compose.waitForIdle()
        } finally { release.countDown() }
        assertTrue(finished.await(5, TimeUnit.SECONDS))
        compose.waitForIdle()
        compose.onNodeWithText("Current unit").assertExists()
        compose.onNodeWithText("Old unit").assertDoesNotExist()
    }

    private fun show(reads: kotlin.coroutines.CoroutineContext = kotlin.coroutines.EmptyCoroutineContext) {
        compose.setContent { InboxTheme { HostOrganizations(home, reads = reads) { _, _ -> } } }
    }
    private fun visible(text: String) {
        compose.waitUntil(5_000) { compose.onAllNodesWithText(text).fetchSemanticsNodes().isNotEmpty() }
    }
}
