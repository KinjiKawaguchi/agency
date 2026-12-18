package agency.android.app.admission.browser

import agency.android.app.FakeNode
import agency.android.app.admission.*
import agency.android.app.admission.credentials.*
import agency.android.client.metrics.Metrics
import agency.android.client.metrics.MetricsRead
import agency.android.client.node.*
import java.time.Instant
import org.junit.Assert.*
import org.junit.Test

/** The node's measurements of itself are the admitted delegate's alone: a disconnected lease is not asked, and an answer that comes after the delegate changed is not an answer. */
class AdmittedMetricsTest {
    private val address = NodeAddress.parse("https://example.test")
    private val store = MemoryCredentials()
    private val lifecycle = CredentialLifecycle(store)
    private val lease = lifecycle.begin(address)
    private val credential = KeptCredential(address, "alice", "fixture.token")
    private val active = AdmittedHomeNode(lease, lifecycle, "alice")
    private fun ready(at: String) = MetricsRead.Ready(Metrics(Instant.parse(at), Instant.parse(at), Instant.parse(at), null, emptyList(), emptyList()))
    private fun rejected(read: () -> Unit) = assertEquals(Failure.NOT_ADMITTED, assertThrows(NodeFailure::class.java) { read() }.reason)

    @Test fun theMeasurementsAreTheDelegatesAnswerForThePeriodAsked() {
        val asked = mutableListOf<Int>()
        active.install(MetricsNode { asked += it; ready("2026-12-10T00:00:00Z") }, credential)
        assertEquals(ready("2026-12-10T00:00:00Z"), active.metrics(7))
        assertEquals(listOf(7), asked)
        active.install(MetricsNode { MetricsRead.Denied }, credential)
        assertEquals(MetricsRead.Denied, active.metrics(1))
    }

    @Test fun aNodeThatCannotGiveThemIsOneTheAppCannotUseForThis() {
        active.install(FakeNode(), credential)
        assertEquals(Failure.UPDATE_NODE, assertThrows(NodeFailure::class.java) { active.metrics(1) }.reason)
        assertFalse(active.needsSignIn())
    }

    @Test fun aDisconnectedLeaseIsNotAsked() {
        var asked = 0
        active.install(MetricsNode { asked++; ready("2026-12-10T00:00:00Z") }, credential)
        lifecycle.forget(address)
        rejected { active.metrics(1) }
        assertEquals(0, asked)
    }

    @Test fun aDelegateReplacedDuringTheReadCannotPublishTheAnswer() {
        active.restore(MetricsNode { active.restore(MetricsNode { ready("2026-12-12T00:00:00Z") }); ready("2026-12-10T00:00:00Z") })
        rejected { active.metrics(1) }
        assertFalse(active.needsSignIn())
        assertEquals(ready("2026-12-12T00:00:00Z"), active.metrics(1))
    }
}

private class MetricsNode(private val read: (Int) -> MetricsRead) : HomeNode by FakeNode(), MetricsHomeNode {
    override fun metrics(days: Int): MetricsRead = read(days)
}
