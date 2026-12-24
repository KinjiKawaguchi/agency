package agency.android.client.organization.claims

import agency.android.client.inbox.*
import agency.android.client.node.*
import java.time.Instant
import org.junit.Assert.*
import org.junit.Test

/** What the claim calls send and what each answer comes to: one that may have taken effect is not known, and is neither failed nor done. */
class SeatClaimsClientTest {
    private class Fixture(guest: Boolean = false) {
        val calls = mutableListOf<String>()
        var status = 200
        var answer = ""
        var sendFailure: Failure? = null
        private val viewer = Me(Account("owner", "Owner"), listOf(Org("acme", "Acme", emptyList())), emptyList(), guest)
        val client = SeatClaimsClient(viewer, { path -> calls += "GET $path"; NodeResponse(status, answer) }, object : WriteChannel {
            override fun session(): NodeResponse = NodeResponse(200, """{"writeToken":"fixture-token"}""")
            override fun send(method: HttpMethod, path: String, token: String, body: String?): NodeResponse {
                calls += "$method $path ${body ?: "-"}"
                sendFailure?.let { throw NodeFailure(it) }
                return NodeResponse(status, answer)
            }
        })
    }

    private fun claim(id: String = "acme.finance", code: String = "3f2a-9c01-77be") =
        """{"id":"$id","org":"acme","seat":"finance","seatLabel":"Finance","deviceLabel":"Firefox on Windows","pairingCode":"$code","redeemedAt":"2026-01-02T03:04:05Z"}"""

    private val link = """{"link":"https://acme.example/claim#code=abc","email":"carol@example.com","localOnly":false}"""

    @Test fun aGuestIsNotAskedAndSendsNothing() {
        val f = Fixture(guest = true)
        assertEquals(ClaimsRead.None, f.client.waiting())
        assertEquals(ClaimWrite.Refused(403, null), f.client.makeLink("acme", "finance", "carol@example.com"))
        assertEquals(ClaimWrite.Refused(403, null), f.client.confirm("acme.finance", "3f2a"))
        assertEquals(ClaimWrite.Refused(403, null), f.client.reject("acme.finance"))
        assertTrue(f.calls.isEmpty())
    }

    @Test fun theWaitingClaimsAreReadAsTheNodeGivesThem() {
        val f = Fixture()
        f.answer = """{"claims":[${claim()}]}"""
        val expected = WaitingClaim("acme.finance", "acme", "finance", "Finance", "Firefox on Windows", "3f2a-9c01-77be", Instant.parse("2026-01-02T03:04:05Z"))
        assertEquals(ClaimsRead.Ready(listOf(expected)), f.client.waiting())
        assertEquals(listOf("GET /api/claims"), f.calls)
    }

    @Test fun theNodesPromptForAClaimIsReadAndAWordItDoesNotKnowIsNone() {
        val f = Fixture()
        for ((word, prompt) in listOf("up" to ScreenPrompt.UP, "ready" to ScreenPrompt.READY, "soon" to null)) {
            f.answer = """{"claims":[${claim().dropLast(1)},"screenPrompt":"$word"}]}"""
            assertEquals(word, prompt, (f.client.waiting() as ClaimsRead.Ready).claims.single().screenPrompt)
        }
        f.answer = """{"claims":[${claim().dropLast(1)},"screenPrompt":1}]}"""
        assertEquals(ClaimsRead.Failed(Failure.INVALID_RESPONSE), f.client.waiting())
    }

    @Test fun aClaimThatDoesNotReadWholeIsAFailureAndAViewerWhoIsNotTheOwnerHasNone() {
        val f = Fixture()
        for (body in listOf("""{"claims":[${claim(id = "acme.audit")}]}""", """{"claims":[${claim(code = "")}]}""", """{"claims":[${claim()},${claim()}]}""", "{}", "")) {
            f.answer = body
            assertEquals(body, ClaimsRead.Failed(Failure.INVALID_RESPONSE), f.client.waiting())
        }
        for (status in listOf(403, 404)) { f.status = status; assertEquals(ClaimsRead.None, f.client.waiting()) }
        f.status = 401
        assertEquals(ClaimsRead.Failed(Failure.NOT_ADMITTED), f.client.waiting())
        f.status = 500
        assertEquals(ClaimsRead.Failed(Failure.REJECTED), f.client.waiting())
    }

    @Test fun aLinkIsAskedWithTheAddressAndReadAsItIs() {
        val f = Fixture()
        f.answer = link
        assertEquals(ClaimWrite.Done(ClaimLink("https://acme.example/claim#code=abc", false)), f.client.makeLink("acme", "finance", "carol@example.com"))
        assertEquals(listOf("""POST /api/orgs/acme/seats/finance/claim-link {"email":"carol@example.com"}"""), f.calls)
        f.answer = link.replace("\"localOnly\":false", "\"localOnly\":true")
        assertEquals(true, (f.client.makeLink("acme", "finance", "carol@example.com") as ClaimWrite.Done).value.isLocalOnly)
    }

    @Test fun aLinkIsInNoText() {
        assertFalse(ClaimLink("https://acme.example/claim#code=abc", false).toString().contains("abc"))
    }

    @Test fun aLinkThatDoesNotReadIsNotKnownAndARefusalKeepsItsCode() {
        val f = Fixture()
        for (body in listOf("", "{}", link.replace("https", "ftp"), link.replace("abc", "a\\u202Ebc"), link.replace("\"localOnly\":false", "\"localOnly\":1"))) {
            f.answer = body
            assertEquals(body, ClaimWrite.NotKnown, f.client.makeLink("acme", "finance", "carol@example.com"))
        }
        f.status = 409
        f.answer = """{"error":"that email is already a guest","code":"claimEmailIsGuest"}"""
        assertEquals(ClaimWrite.Refused(409, "claimEmailIsGuest"), f.client.makeLink("acme", "finance", "carol@example.com"))
        f.status = 500
        assertEquals(ClaimWrite.NotKnown, f.client.makeLink("acme", "finance", "carol@example.com"))
    }

    @Test fun aConfirmSendsTheCodeThatWasShownAndSaysWhetherItIsSignedOrHeld() {
        val f = Fixture()
        f.answer = """{"org":"acme","seat":"finance","version":4}"""
        assertEquals(ClaimWrite.Done(Confirmation.SIGNED), f.client.confirm("acme.finance", "3f2a-9c01-77be"))
        f.status = 202
        f.answer = "{}"
        assertEquals(ClaimWrite.Done(Confirmation.HELD), f.client.confirm("acme.finance", "3f2a-9c01-77be"))
        assertEquals("""POST /api/claims/acme.finance/confirm {"pairingCode":"3f2a-9c01-77be"}""", f.calls.first())
    }

    @Test fun aRejectIsDoneByItsStatusAndABadClaimIdIsAFailureBeforeTheNetwork() {
        val f = Fixture()
        f.status = 204
        assertEquals(ClaimWrite.Done(Unit), f.client.reject("acme.finance"))
        assertEquals(listOf("POST /api/claims/acme.finance/reject {}"), f.calls)
        f.calls.clear()
        for (id in listOf("", "acme", "acme.finance.x", "../reject", "acme.finance?x=1"))
            assertEquals(id, ClaimWrite.Failed(Failure.INVALID_INPUT), f.client.reject(id))
        assertTrue(f.calls.isEmpty())
    }

    @Test fun aSendThatMayHaveGoneOutIsNotKnown() {
        val f = Fixture()
        f.sendFailure = Failure.TRANSPORT
        assertEquals(ClaimWrite.NotKnown, f.client.confirm("acme.finance", "3f2a"))
    }
}
