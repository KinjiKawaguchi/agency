package agency.android.app.organization

import agency.android.app.FakeNode
import agency.android.app.admission.*
import agency.android.client.organization.*
import kotlinx.coroutines.flow.*
import java.util.concurrent.atomic.AtomicInteger

internal class OrganizationNode(val source: Organizations, val inboxNode: FakeNode = FakeNode()) :
    HomeNode by inboxNode, OrganizationHomeNode {
    override val organizationSession: StateFlow<Any> = MutableStateFlow<Any>(Any()).asStateFlow()
    val discoveries = AtomicInteger()
    override fun organizations(): Organizations { discoveries.incrementAndGet(); return source }
}

internal class OrganizationSource(label: String) : Organizations {
    override val account = "alice"
    override val isGuest = false
    override val organizations = listOf(OrganizationRef("acme", "Acme"))
    private val chart = OrganizationChart("acme", "Acme", 1, 1, null, null,
        listOf(ChartUnit("product", label, null, null, null, ChartHolds(0, 0), null, null)), emptyList())
    val reads = AtomicInteger()
    var answer: () -> ChartRead = { ChartRead.Ready(chart) }
    override fun chart(org: String): ChartRead { reads.incrementAndGet(); return answer() }
}
