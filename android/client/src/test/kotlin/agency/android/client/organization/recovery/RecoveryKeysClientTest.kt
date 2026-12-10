package agency.android.client.organization.recovery

import agency.android.client.inbox.*
import agency.android.client.node.*
import agency.android.client.organization.OrganizationClient
import org.junit.Assert.*
import org.junit.Test

/**
 * Whether each org the node holds the root key of has a recovery key, as the node's answer about the viewer says it: only the orgs the viewer holds the root of, only what the node said
 * (a missing or odd answer is "not known", never "not made"), and nothing but the state and the day. Nothing here is sent to a node: the answers are fixed texts.
 */
class RecoveryKeysClientTest {
    private val viewer = Me(Account("owner", "Owner"), listOf(Org("acme", "Acme", emptyList(), true)), emptyList(), false)

    private fun org(id: String, isRoot: String = "true", key: String? = null, label: String = id.replaceFirstChar { it.uppercase() }) =
        """{"id":"$id","label":"$label","isRoot":$isRoot,"teams":[]${key?.let { ""","recoveryKey":$it""" } ?: ""}}"""
    private fun body(vararg orgs: String) = """{"account":{"id":"owner","label":"Owner","fingerprint":"fp"},"orgs":[${orgs.joinToString(",")}],"funding":[]}"""

    private class Fixture(guest: Boolean = false, var status: Int = 200, var answer: String = "{}") {
        val paths = mutableListOf<String>()
        var offline = false
        val client = RecoveryKeysClient(Me(Account("owner", "Owner"), emptyList(), emptyList(), guest)) { path ->
            paths += path
            if (offline) throw NodeFailure(Failure.TRANSPORT)
            NodeResponse(status, answer)
        }
    }

    private fun keys(vararg orgs: String): List<OrgRecoveryKey> = (Fixture(answer = body(*orgs)).client.read() as RecoveryKeysRead.Ready).keys

    @Test fun aGuestIsNotAskedAndTheRouteIsTheOneAnswerAboutTheViewer() {
        val guest = Fixture(guest = true)
        assertEquals(RecoveryKeysRead.Denied, guest.client.read())
        assertTrue(guest.paths.isEmpty())
        val f = Fixture(answer = body(org("acme")))
        f.client.read()
        assertEquals(listOf("/api/me"), f.paths)
    }

    @Test fun onlyTheOrgsWhoseRootKeyTheNodeHoldsAreListedInTheNodesOrderAndAnOrgItDidNotSayForIsNotKnown() {
        val read = keys(
            org("beta", key = """{"isSet":true}"""), org("member", isRoot = "false", key = """{"isSet":false}"""), org("acme"),
            org("older", isRoot = "null"), org("gamma", key = """{"isSet":false}"""),
        )
        assertEquals(listOf("beta", "acme", "gamma"), read.map { it.org })
        assertEquals(listOf(RecoveryKeyState.MADE, RecoveryKeyState.NOT_KNOWN, RecoveryKeyState.NOT_MADE), read.map { it.state })
        assertEquals("Beta", read.first().label)
    }

    @Test fun anAnswerThatIsNotIsSetBooleanIsANodeThatDidNotSayAndDoesNotTakeTheOthersAway() {
        for (odd in listOf("\"yes\"", "7", "[]", "{}", """{"isSet":"yes"}""", """{"isSet":null}""", """{"isSet":1}""", "null")) {
            val read = keys(org("acme", key = odd), org("beta", key = """{"isSet":true}"""))
            assertEquals(odd, listOf(RecoveryKeyState.NOT_KNOWN, RecoveryKeyState.MADE), read.map { it.state })
        }
    }

    @Test fun theDayIsKeptOnlyForAKeyThatIsMadeAndOnlyWhenItIsATime() {
        val at = "2026-12-03T12:00:00Z"
        assertEquals(at, keys(org("acme", key = """{"isSet":true,"madeAt":"$at"}""")).single().madeAt)
        assertNull(keys(org("acme", key = """{"isSet":false,"madeAt":"$at"}""")).single().madeAt)
        for (odd in listOf("\"not a time\"", "\"2026-12-03\"", "\"2026-12-03T12:00:00+09:00\"", "5", "null", "\"\"")) {
            assertNull(odd, keys(org("acme", key = """{"isSet":true,"madeAt":$odd}""")).single().madeAt)
        }
    }

    @Test fun aLabelIsMadePrintableAndNothingElseOfTheKeyIsRead() {
        val read = keys(org("acme", key = """{"isSet":true,"fingerprint":"secret","words":"one two"}""", label = "Ac\\u202Eme")).single()
        assertEquals("Ac?me", read.label)
        assertFalse(read.toString().contains("secret") || read.toString().contains("one two"))
    }

    @Test fun anAnswerThatIsNotAnAnswerAboutTheViewerIsRefused() {
        for (bad in listOf("", "null", "[]", "{}", """{"orgs":{}}""", """{"orgs":[7]}""", """{"orgs":[{"label":"A","isRoot":true}]}""", """{"orgs":[{"id":"a","isRoot":true}]}""", "not json")) {
            assertEquals(bad, RecoveryKeysRead.Failed(Failure.INVALID_RESPONSE), Fixture(answer = bad).client.read())
        }
    }

    @Test fun aSignInThatEndedAndAFailureAreToldApartAndNothingOfTheAnswerIsKept() {
        for ((status, expected) in listOf(302 to Failure.NOT_ADMITTED, 401 to Failure.NOT_ADMITTED, 403 to Failure.REJECTED, 404 to Failure.REJECTED, 500 to Failure.REJECTED)) {
            val answer = Fixture(status = status, answer = "private node text").client.read()
            assertEquals(RecoveryKeysRead.Failed(expected), answer)
            assertFalse(answer.toString().contains("private"))
        }
        val f = Fixture(answer = body(org("acme"))); f.offline = true
        assertEquals(RecoveryKeysRead.Failed(Failure.TRANSPORT), f.client.read())
    }

    @Test fun theStatusRangesAreExactAtTheirEdges() {
        val answer = body(org("acme", key = """{"isSet":true}"""))
        for (status in listOf(200, 204, 299)) assertTrue("$status", Fixture(status = status, answer = answer).client.read() is RecoveryKeysRead.Ready)
        for (status in listOf(300, 301, 399, 401)) assertEquals("$status", RecoveryKeysRead.Failed(Failure.NOT_ADMITTED), Fixture(status = status, answer = answer).client.read())
        for (status in listOf(100, 199, 400, 402, 403, 404, 499, 500, 599)) {
            assertEquals("$status", RecoveryKeysRead.Failed(Failure.REJECTED), Fixture(status = status, answer = answer).client.read())
        }
    }

    @Test fun anAdapterThatDoesNotSayHasNoReader() {
        val orgs = object : agency.android.client.organization.Organizations {
            override val account = "owner"
            override val isGuest = false
            override val organizations = emptyList<agency.android.client.organization.OrganizationRef>()
            override fun chart(org: String) = agency.android.client.organization.ChartRead.Unsupported
        }
        assertNull(orgs.recoveryKeys)
    }

    @Test fun theReaderIsThereForEveryAdmittedSessionAndAsksTheNodeEachTimeItIsRead() {
        val asked = mutableListOf<String>()
        val source = OrganizationClient(emptySet(), viewer) { path -> asked += path; NodeResponse(200, body(org("acme", key = """{"isSet":false}"""))) }.recoveryKeys!!
        assertEquals(RecoveryKeyState.NOT_MADE, (source.read() as RecoveryKeysRead.Ready).keys.single().state)
        source.read()
        assertEquals(listOf("/api/me", "/api/me"), asked)
    }

    @Test fun theWorstOfSeveralOrgsIsNotMadeThenNotKnownThenMade() {
        fun of(vararg states: RecoveryKeyState) = states.mapIndexed { at, state -> OrgRecoveryKey("o$at", "O", state) }
        assertEquals(RecoveryKeyState.NOT_MADE, worstOf(of(RecoveryKeyState.MADE, RecoveryKeyState.NOT_MADE, RecoveryKeyState.NOT_KNOWN)))
        assertEquals(RecoveryKeyState.NOT_KNOWN, worstOf(of(RecoveryKeyState.MADE, RecoveryKeyState.NOT_KNOWN)))
        assertEquals(RecoveryKeyState.MADE, worstOf(of(RecoveryKeyState.MADE, RecoveryKeyState.MADE)))
        assertNull(worstOf(emptyList()))
    }

    @Test fun theCommandMakesTheKeyOrReplacesTheOneThatIsThereForAnIdTheNodeWouldHaveMadeAndNamesNoOrgForAnyOther() {
        fun command(id: String, state: RecoveryKeyState) = OrgRecoveryKey(id, "L", state).command
        assertEquals("agency root-recovery --org acme", command("acme", RecoveryKeyState.NOT_MADE))
        assertEquals("agency root-recovery --org acme", command("acme", RecoveryKeyState.NOT_KNOWN))
        assertEquals("agency root-recovery --org acme --replace", command("acme", RecoveryKeyState.MADE))
        assertTrue(command("a".repeat(40), RecoveryKeyState.NOT_MADE).endsWith("a".repeat(40)))
        for (bad in listOf("acme; rm -rf", "-x", "", "Acme", "a b", "a/b", "a".repeat(41), "é", "a\nb")) {
            assertEquals(bad, "agency root-recovery", command(bad, RecoveryKeyState.MADE))
        }
    }
}
