package agency.android.client.node

import agency.android.client.pairing.DecisionLog
import agency.android.client.pairing.LoggedDecision
import org.junit.Assert.*
import org.junit.Test

/** The decision log is asked once, for the most the node gives, and a status that is not an answer is a failure. */
class NodeDecisionLogTest {
    private val release = AppRelease("1.0.0", "1")
    private val asked = mutableListOf<String>()
    private fun client(status: Int, body: String) = NodeClient(NodeTransport { path, _, _ -> asked += path; NodeResponse(status, body) }, release)
    private val one = """{"entries":[{"org":"acme","state":{"kind":"queued"},"signer":"d-phone"}]}"""

    @Test fun theLogIsAskedOnceForTheMostEntriesAndRead() {
        assertEquals(DecisionLog(listOf(LoggedDecision("acme", "d-phone", true)), false), client(200, one).decisionLog())
        assertEquals(listOf("/api/decisions?limit=200"), asked)
    }

    @Test fun aSignInEndIsNotAdmittedAndAnyOtherStatusThatIsNoAnswerIsRejectedNeverAnEmptyLog() {
        for (status in listOf(302, 307, 401, 403)) assertEquals(status.toString(), Failure.NOT_ADMITTED, assertThrows(NodeFailure::class.java) { client(status, one).decisionLog() }.reason)
        for (status in listOf(400, 404, 500, 503)) assertEquals(status.toString(), Failure.REJECTED, assertThrows(NodeFailure::class.java) { client(status, one).decisionLog() }.reason)
    }

    @Test fun anAnswerThatCannotBeReadWholeIsAFailureAndNotACountOfSome() {
        val bad = """{"entries":[{"org":"acme","state":{"kind":"queued"},"signer":"d-phone"},{"org":"Acme","state":{"kind":"queued"}}]}"""
        assertEquals(Failure.INVALID_RESPONSE, assertThrows(NodeFailure::class.java) { client(200, bad).decisionLog() }.reason)
    }
}
