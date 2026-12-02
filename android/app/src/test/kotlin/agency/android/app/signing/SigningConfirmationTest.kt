package agency.android.app.signing

import agency.android.client.inbox.AnswerWith
import agency.android.client.inbox.RequestOption
import org.junit.Assert.*
import org.junit.Test

class SigningConfirmationTest {
    @Test fun titleAndLabelAreResolvedFromTheResponseAndMadePrintable() {
        val fixture = SigningFixture()
        val item = fixture.item.copy(request = fixture.item.request.copy(title = "Request\u202e title",
            options = listOf(RequestOption("no", "Decline", false), RequestOption("yes", "App\u0000rove", true))))
        val decision = fixture.decision.copy(item = item)
        assertEquals(SigningConfirmation("Request? title", "App?rove", "Yes"), decision.confirmation())
        assertNull(decision.copy(response = decision.response.copy(choice = null)).confirmation().choice)
    }

    @Test fun aDifferentRequestTargetOrUnknownChoiceCannotLabelASignature() {
        val fixture = SigningFixture()
        val decision = fixture.decision
        val item = fixture.item
        val invalid = listOf(
            decision.copy(item = item.copy(key = item.key.copy(request = "another"))),
            decision.copy(item = item.copy(request = item.request.copy(id = "another"))),
            decision.copy(item = item.copy(request = item.request.copy(answerWith = AnswerWith("judge", "board#1")))),
            decision.copy(response = decision.response.copy(choice = "unknown")),
            decision.copy(item = item.copy(request = item.request.copy(options = item.request.options + item.request.options))),
        )
        for (input in invalid) {
            try { input.confirmation(); fail("A mismatched decision supplied the prompt") }
            catch (_: IllegalArgumentException) { }
        }
    }
}
