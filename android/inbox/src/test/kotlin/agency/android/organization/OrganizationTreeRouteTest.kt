package agency.android.organization

import agency.android.client.node.*
import agency.android.client.organization.*
import agency.android.inbox.InboxTheme
import androidx.compose.runtime.*
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlin.coroutines.EmptyCoroutineContext
import kotlinx.coroutines.Dispatchers

/**
 * Reads run in the composition's own test scheduler (`EmptyCoroutineContext`), so an idle composition has drawn every answer and each
 * check reads the state once. Only the old discovery of [OrganizationTreeRouteTest.changingTheSessionDropsAnOldBlockedDiscovery] blocks on
 * a thread of its own, since that is what it is about.
 */
private val SCHEDULED = EmptyCoroutineContext

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class OrganizationTreeRouteTest {
    @get:Rule val compose = createComposeRule()
    @Test fun invalidOrganizationIdInDiscoveryShowsFailureAndNeverAnEmptyList() {
        val reads = AtomicInteger()
        compose.setContent { InboxTheme { OrganizationTreeRouteContent({
            reads.incrementAndGet(); throw NodeFailure(Failure.INVALID_INPUT)
        }, { _, _ -> }, SCHEDULED) } }
        compose.onNodeWithText("This page could not be loaded.").assertExists()
        compose.onNodeWithText("Nothing yet").assertDoesNotExist()
        compose.onNodeWithText("Read again").performClick()
        compose.waitForIdle()
        compose.onNodeWithText("This page could not be loaded.").assertExists()
        assertEquals(2, reads.get())
        compose.onNodeWithText("Nothing yet").assertDoesNotExist()
    }
    @Test fun changingTheSessionDropsAnOldBlockedDiscovery() {
        var session by mutableStateOf(0)
        val started = CountDownLatch(1)
        val release = CountDownLatch(1)
        val finished = CountDownLatch(1)
        fun source(label: String) = object : Organizations {
            override val account = "alice"
            override val isGuest = false
            override val organizations = listOf(OrganizationRef("acme", label))
            override fun chart(org: String): ChartRead = ChartRead.Ready(agency.android.organization.chart(org))
        }
        compose.setContent {
            val current = session
            InboxTheme { OrganizationTreeRoute(current, {
                if (current == 0) {
                    started.countDown()
                    try { check(release.await(10, TimeUnit.SECONDS)); source("Old organization") }
                    finally { finished.countDown() }
                } else source("Current organization")
            }, { _, _ -> }, if (current == 0) Dispatchers.IO else SCHEDULED) }
        }
        try {
            assertTrue(started.await(5, TimeUnit.SECONDS))
            compose.runOnIdle { session = 1 }
            compose.onNodeWithText("Current organization").assertExists()
            release.countDown()
            assertTrue(finished.await(5, TimeUnit.SECONDS))
            compose.waitForIdle()
            compose.onNodeWithText("Old organization").assertDoesNotExist()
            compose.onNodeWithText("Current organization").assertExists()
        } finally { release.countDown() }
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
        compose.setContent { InboxTheme { OrganizationTreeRouteContent({ source }, { _, _ -> }, SCHEDULED) } }
        assertEquals(1, compose.onAllNodesWithText("Read again").fetchSemanticsNodes().size)
        compose.onNodeWithText("Read again").performClick()
        compose.waitForIdle()
        assertEquals(2, compose.onAllNodesWithText("App").fetchSemanticsNodes().size)
        compose.onNodeWithText("denied").assertDoesNotExist()
        compose.onNodeWithText("Read again").assertDoesNotExist()
        assertEquals(1, good.get()); assertEquals(2, bad.get()); assertEquals(1, denied.get())
    }
}
