package agency.android.app.admission

import agency.android.app.desk.TalkTestNode
import org.junit.Assert.assertEquals
import org.junit.Test

class ClientHomeNodeTest {
    @Test fun theRealAdapterAnswersTheVersionTheNodeGaveOfItself() {
        TalkTestNode().use { server -> assertEquals("0.8.0", ClientHomeNode(server.node()).nodeVersion()) }
    }
}
