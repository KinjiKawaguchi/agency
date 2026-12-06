package agency.android.organization

import agency.android.client.node.*
import agency.android.client.organization.*
import agency.android.inbox.InboxTheme
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.util.concurrent.atomic.AtomicInteger

/** The route reads on `Dispatchers.IO`, real threads: a loaded machine takes seconds, so a wait is long and still ends a hung read. */
private const val READ_WAIT_MS = 20_000L

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class OrganizationTreeRouteTest {
    @get:Rule val compose = createComposeRule()
    @Test fun invalidOrganizationIdInDiscoveryShowsFailureAndNeverAnEmptyList() {
        val reads = AtomicInteger()
        compose.setContent { InboxTheme { OrganizationTreeRouteContent({
            reads.incrementAndGet(); throw NodeFailure(Failure.INVALID_INPUT)
        }, { _, _ -> }) } }
        compose.waitUntil(READ_WAIT_MS) { compose.onAllNodesWithText("This page could not be loaded.").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithText("Nothing yet").assertDoesNotExist()
        compose.onNodeWithText("Read again").performClick()
        compose.waitUntil(READ_WAIT_MS) {
            compose.onAllNodesWithText("This page could not be loaded.").fetchSemanticsNodes().isNotEmpty() && reads.get() >= 2
        }
        assertEquals(2, reads.get())
        compose.onNodeWithText("Nothing yet").assertDoesNotExist()
    }
    @Test fun retryReadsOnlyTheFailedOrganizationAndNeverTheDeniedOne() {
        val good = AtomicInteger(); val bad = AtomicInteger(); val denied = AtomicInteger()
        val source = OrganizationTreeSource(listOf("good", "bad", "denied").map { OrganizationRef(it, it) }) { org ->
            when (org) {
                "good" -> { good.incrementAndGet(); ChartRead.Ready(chart(org)) }
                "bad" -> if (bad.incrementAndGet() == 1) ChartRead.Failed(Failure.TRANSPORT) else ChartRead.Ready(chart(org))
                else -> { denied.incrementAndGet(); ChartRead.Denied }
            }
        }
        compose.setContent { InboxTheme { OrganizationTreeRouteContent({ source }, { _, _ -> }) } }
        compose.waitUntil(READ_WAIT_MS) { compose.onAllNodesWithText("Read again").fetchSemanticsNodes().size == 1 }
        compose.onNodeWithText("Read again").performClick()
        compose.waitUntil(READ_WAIT_MS) { compose.onAllNodesWithText("App").fetchSemanticsNodes().size == 2 }
        // Each organization is read on its own: the denied one may answer after the retried one, and its header leaves then.
        compose.waitUntil(READ_WAIT_MS) { compose.onAllNodesWithText("denied").fetchSemanticsNodes().isEmpty() }
        assertEquals(1, good.get()); assertEquals(2, bad.get()); assertEquals(1, denied.get())
    }
}
