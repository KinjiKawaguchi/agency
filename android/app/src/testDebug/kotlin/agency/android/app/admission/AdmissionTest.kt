package agency.android.app.admission

import agency.android.client.node.*
import org.junit.Assert.*
import org.junit.Test
import kotlinx.coroutines.runBlocking

class AdmissionTest {
    private val admission = DevelopmentAdmission(AppRelease("0.0.1", "1"))

    @Test fun permitsOnlyExplicitDisposableLoopbackPortsWithoutReadingThem() = runBlocking {
        for (host in listOf("127.0.0.1", "[::1]")) for (port in listOf(4700, 4799)) {
            assertNotNull(admission.open(NodeAddress.parse("http://$host:$port")))
        }
    }

    @Test fun publicNodesImplicitPortsAndOtherLocalServicesCannotSkipSignIn() {
        for (address in listOf("https://node.example", "https://127.0.0.1:4700", "http://127.0.0.1",
            "http://127.0.0.1:4699", "http://127.0.0.1:4800", "http://[::1]:4400")) {
            assertThrows(AdmissionUnavailable::class.java) { runBlocking { admission.open(NodeAddress.parse(address)) } }
        }
    }
}
