package agency.android.client.organization.outcomes

import agency.android.client.node.Failure
import org.junit.Assert.*
import org.junit.Test

class OutcomesValueLimitTest {
    @Test fun measuredNumbersAndBaselineStayWithinTheWireLimit() {
        val fixture = OutcomesFixture()
        for (value in listOf("1000000000000000", "-1000000000000000")) {
            fixture.body = outcomesBody().replace("-2.5", value)
            assertTrue(fixture.reader.read("acme") is OutcomesRead.Ready)
        }
        for (value in listOf("1000000000000001", "-1000000000000001", "1e308")) {
            fixture.body = outcomesBody().replace("-2.5", value)
            assertEquals(OutcomesRead.Failed(Failure.INVALID_RESPONSE), fixture.reader.read("acme"))
            fixture.body = outcomesBody().replace("\"value\":2}", "\"value\":$value}")
            assertEquals(OutcomesRead.Failed(Failure.INVALID_RESPONSE), fixture.reader.read("acme"))
        }
    }
}
