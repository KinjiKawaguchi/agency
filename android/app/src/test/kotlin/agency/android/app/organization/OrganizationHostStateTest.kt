package agency.android.app.organization

import agency.android.app.FakeKeys
import agency.android.app.admission.Admission
import agency.android.app.desk.HostModel
import agency.android.app.enrollment.Enrollment
import kotlinx.coroutines.*
import kotlinx.coroutines.test.*
import org.junit.After
import org.junit.Assert.*
import org.junit.Before
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class OrganizationHostStateTest {
    private val dispatcher = StandardTestDispatcher()
    private val node = OrganizationNode(OrganizationSource("Unit"))
    private val model = HostModel(Admission { node }, Enrollment(FakeKeys()), dispatcher)
    @Before fun setup() { Dispatchers.setMain(dispatcher) }
    @After fun finish() { model.disconnect(); Dispatchers.resetMain() }

    @Test fun hostKeepsTheSourceAcrossRefreshAndDropsItOnDisconnect() = runTest(dispatcher) {
        assertNull(model.state.value.organizations)
        model.connect("http://127.0.0.1:4700")
        advanceUntilIdle()
        assertSame(node, model.state.value.organizations)
        model.refresh()
        advanceUntilIdle()
        assertSame(node, model.state.value.organizations)
        model.disconnect()
        advanceUntilIdle()
        assertNull(model.state.value.organizations)
    }

    @Test fun guestDoesNotAcquireAnOrganizationSource() = runTest(dispatcher) {
        node.inboxNode.snapshot = node.inboxNode.snapshot.let { it.copy(me = it.me.copy(isGuest = true)) }
        model.connect("http://127.0.0.1:4700")
        advanceUntilIdle()
        assertNull(model.state.value.organizations)
        assertEquals(0, node.discoveries.get())
    }
}
