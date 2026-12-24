package agency.android.app.admission.browser

import agency.android.app.FakeNode
import agency.android.app.admission.*
import agency.android.app.admission.credentials.*
import agency.android.client.node.*
import agency.android.client.organization.claims.*
import org.junit.Assert.*
import org.junit.Test

/** The claim calls belong to the admission they are made under: a list or an answer that comes after it changed is never taken for the node's, and a sign-in end ends it. */
class AdmittedSeatClaimsTest {
    private val address = NodeAddress.parse("https://example.test")
    private val store = MemoryCredentials()
    private val lifecycle = CredentialLifecycle(store)
    private val lease = lifecycle.begin(address)
    private val credential = KeptCredential(address, "alice", "fixture.token")
    private val active = AdmittedHomeNode(lease, lifecycle, "alice")
    private val link = ClaimWrite.Done(ClaimLink("https://acme.example/claim#code=abc", false))

    private fun install(claims: Claims) = active.install(ClaimsNode(claims), credential)

    @Test fun eachCallIsTheDelegatesAnswer() {
        val claims = Claims()
        claims.made = link
        install(claims)
        assertEquals(ClaimsRead.Ready(emptyList()), active.seatClaims.waiting())
        assertEquals(link, active.seatClaims.makeLink("acme", "finance", "carol@example.com"))
        assertEquals(ClaimWrite.Done(Confirmation.HELD), active.seatClaims.confirm("acme.finance", "3f2a"))
        assertEquals(ClaimWrite.Done(Unit), active.seatClaims.reject("acme.finance"))
        assertEquals(listOf("waiting", "makeLink acme finance carol@example.com", "confirm acme.finance 3f2a", "reject acme.finance"), claims.asked)
    }

    @Test fun aNodeThatHasNoClaimCallsIsOneTheAppCannotUseForThis() {
        active.install(FakeNode(), credential)
        assertEquals(ClaimsRead.Failed(Failure.UPDATE_NODE), active.seatClaims.waiting())
        assertEquals(ClaimWrite.Failed(Failure.UPDATE_NODE), active.seatClaims.reject("acme.finance"))
        assertFalse(active.needsSignIn())
    }

    @Test fun aDisconnectedLeaseIsNotAsked() {
        val claims = Claims()
        install(claims)
        lifecycle.forget(address)
        assertEquals(ClaimsRead.Failed(Failure.NOT_ADMITTED), active.seatClaims.waiting())
        assertEquals(ClaimWrite.Failed(Failure.NOT_ADMITTED), active.seatClaims.confirm("acme.finance", "3f2a"))
        assertTrue(claims.asked.isEmpty())
    }

    @Test fun anAnswerThatComesAfterADisconnectIsNeitherDoneNorFailed() {
        val claims = Claims()
        claims.made = link
        claims.during = { lifecycle.forget(address) }
        install(claims)
        assertEquals(ClaimWrite.NotKnown, active.seatClaims.makeLink("acme", "finance", "carol@example.com"))
    }

    @Test fun aSignInEndedByTheNodeEndsTheAdmission() {
        val claims = Claims()
        claims.made = ClaimWrite.Failed(Failure.NOT_ADMITTED)
        install(claims)
        assertEquals(ClaimWrite.Failed(Failure.NOT_ADMITTED), active.seatClaims.makeLink("acme", "finance", "carol@example.com"))
        assertTrue(active.needsSignIn())
    }

    @Test fun aNodeThatCannotBeOpenedIsAFailureOfTheCallAndNothingIsThrown() {
        val claims = ClientSeatClaims { throw NodeFailure(Failure.TRANSPORT) }
        assertEquals(ClaimsRead.Failed(Failure.TRANSPORT), claims.waiting())
        assertEquals(ClaimWrite.Failed(Failure.TRANSPORT), claims.makeLink("acme", "finance", "carol@example.com"))
        assertEquals(ClaimWrite.Failed(Failure.TRANSPORT), claims.confirm("acme.finance", "3f2a"))
        assertEquals(ClaimWrite.Failed(Failure.TRANSPORT), claims.reject("acme.finance"))
    }

    @Test fun anOpenedNodesCallsAreItsOwn() {
        val opened = Claims()
        val claims = ClientSeatClaims { opened }
        claims.waiting()
        claims.confirm("acme.finance", "3f2a")
        claims.reject("acme.finance")
        claims.makeLink("acme", "finance", "carol@example.com")
        assertEquals(listOf("waiting", "confirm acme.finance 3f2a", "reject acme.finance", "makeLink acme finance carol@example.com"), opened.asked)
    }
}

private class Claims : SeatClaims {
    val asked = mutableListOf<String>()
    var made: ClaimWrite<ClaimLink> = ClaimWrite.NotKnown
    var during: () -> Unit = {}

    override fun waiting(): ClaimsRead = ClaimsRead.Ready(emptyList()).also { asked += "waiting" }

    override fun makeLink(org: String, seat: String, email: String): ClaimWrite<ClaimLink> = made.also { asked += "makeLink $org $seat $email"; during() }

    override fun confirm(claim: String, pairingCode: String): ClaimWrite<Confirmation> = ClaimWrite.Done(Confirmation.HELD).also { asked += "confirm $claim $pairingCode" }

    override fun reject(claim: String): ClaimWrite<Unit> = ClaimWrite.Done(Unit).also { asked += "reject $claim" }
}

private class ClaimsNode(override val seatClaims: SeatClaims) : HomeNode by FakeNode(), SeatClaimsHomeNode
