package agency.android.client.organization.history

import agency.android.client.inbox.*
import agency.android.client.node.*
import java.time.Instant
import org.junit.Assert.*
import org.junit.Test

/** The history of an org as the node says it: consecutive versions, a verdict only in the node's own words, a gap listed and never silent, and every text plain. */
class OrgHistoryClientTest {
    private val day = "2026-11-02T09:30:00Z"
    private fun kept(version: Int, signature: String = "valid", extra: String = "", changes: String = "\"add member carol\"", at: String = day): String {
        val key = if (signature == "valid" && !extra.contains("signedBy")) ""","signedBy":"root key ab12"""" else ""
        return """{"version":$version,"isKept":true,"at":"$at","signature":"$signature","changes":[$changes]$key$extra}"""
    }
    private fun unkept(version: Int, extra: String = "", changes: String = "") = """{"version":$version,"isKept":false,"changes":[$changes]$extra}"""
    private fun page(vararg entries: String, more: String = "") = """{"entries":[${entries.joinToString(",")}]$more}"""

    private class Fixture(guest: Boolean = false) {
        val paths = mutableListOf<String>()
        var status = 200
        val answers = mutableMapOf<String, String>()
        var offline = false
        private val viewer = Me(Account("owner", "Owner"), listOf(Org("acme", "Acme", emptyList()), Org("globex", "Globex", emptyList())), emptyList(), guest)
        val client = OrgHistoryClient(viewer) { path ->
            paths += path
            if (offline) throw NodeFailure(Failure.TRANSPORT)
            NodeResponse(status, answers[path] ?: "")
        }
    }

    private fun Fixture.ask(answer: String, after: Long? = null, org: String = "acme"): HistoryRead {
        val path = "/api/orgs/$org/history?limit=50" + (after?.let { "&after=$it" } ?: "")
        answers[path] = answer
        return client.read(org, after)
    }
    private fun refused(answer: String, after: Long? = null): Boolean = Fixture().ask(answer, after) == HistoryRead.Failed(Failure.INVALID_RESPONSE)
    private fun entries(answer: String, after: Long? = null) = ((Fixture().ask(answer, after)) as HistoryRead.Ready).page.entries

    @Test fun aGuestAndAnOrgOfNoAccountAreNotAskedAndABadNameOrPageIsRefusedBeforeTheNetwork() {
        val guest = Fixture(guest = true)
        assertEquals(HistoryRead.Denied, guest.client.read("acme", null))
        val f = Fixture()
        assertEquals(HistoryRead.Denied, f.client.read("outside", null))
        assertEquals(HistoryRead.Failed(Failure.INVALID_INPUT), f.client.read("../acme", null))
        assertEquals(HistoryRead.Failed(Failure.INVALID_INPUT), f.client.read("acme", 0))
        assertEquals(HistoryRead.Failed(Failure.INVALID_INPUT), f.client.read("acme", -3))
        assertTrue(guest.paths.isEmpty() && f.paths.isEmpty())
    }

    @Test fun thePageAskedForIsAfterTheLastVersionHeldAndTheLimitIsOurs() {
        val f = Fixture()
        f.ask(page(kept(1)))
        f.ask(page(kept(8)), after = 7)
        assertEquals(listOf("/api/orgs/acme/history?limit=50", "/api/orgs/acme/history?limit=50&after=7"), f.paths)
    }

    @Test fun aKeptVersionHasItsTimeItsSignatureAndItsChangesAndNothingTheNodeLeftOutIsInvented() {
        val read = entries(page(kept(1, extra = ""","signedBy":"root key ab12","follows":true,"comparedWith":null,"unit":"u1","agent":"a1","note":"hello""""),
            kept(2, "invalid", ""","signedBy":"root key cd34","unit":"u2","agent":"a2","follows":false"""), kept(3, "notChecked", changes = "")))
        assertEquals(listOf(1L, 2L, 3L), read.map { it.version })
        assertEquals(SignatureCheck.VALID, read[0].signature)
        assertEquals("root key ab12", read[0].signedBy)
        assertEquals(Instant.parse(day), read[0].at)
        assertEquals(true, read[0].follows)
        assertEquals(listOf("add member carol"), read[0].changes)
        assertEquals(SignatureCheck.INVALID, read[1].signature)
        assertEquals("a key is given only beside a valid signature", null, read[1].signedBy)
        assertEquals("the unit and the agent are given only beside a valid signature", listOf(null, null), listOf(read[1].unit, read[1].agent))
        assertEquals(false, read[1].follows)
        assertEquals(SignatureCheck.NOT_CHECKED, read[2].signature)
        assertEquals(emptyList<String>(), read[2].changes)
        assertNull("an absent flag is not known, never follows", read[2].follows)
        assertEquals(listOf("u1", "a1"), listOf(read[0].unit, read[0].agent))
        listOf("hello", "u2", "a2").forEach { assertFalse("$it is not kept", read.toString().contains(it)) }
    }

    @Test fun aValidSignatureWithoutTheKeyThatSignedItRefusesThePage() {
        assertTrue(refused(page("""{"version":1,"isKept":true,"at":"$day","signature":"valid","changes":[]}""")))
        assertTrue(refused(page("""{"version":1,"isKept":true,"at":"$day","signature":"valid","signedBy":null,"changes":[]}""")))
        assertTrue(refused(page("""{"version":1,"isKept":true,"at":"$day","signature":"valid","signedBy":"","changes":[]}""")))
        assertTrue(refused(page("""{"version":1,"isKept":true,"at":"$day","signature":"valid","signedBy":7,"changes":[]}""")))
        assertTrue(Fixture().ask(page("""{"version":1,"isKept":true,"at":"$day","signature":"invalid","changes":[]}""")) is HistoryRead.Ready)
        assertTrue(Fixture().ask(page("""{"version":1,"isKept":true,"at":"$day","signature":"notChecked","changes":[]}""")) is HistoryRead.Ready)
    }

    /** The signer lines as the node writes them (crates/agency-core/src/audit.rs): the root's key, the recovery key, a person's unit key, an agent's unit key with the note it wrote. */
    private val rootLine = "root key 3f9c-a1b2"
    private val recoveryLine = "recovery key 9a9a-1111"
    private val unitLine = "alice, with key 77d0-e4c5 of unit dev, marked by the root's node"
    private val agentLine = "agent scout, with key 3f9c-a1b2 of unit dev, marked by the root's node, asked as \\\"staffing\\\""

    @Test fun eachKindOfSignerKeepsTheNodesLineAndTheUnitAndTheAgentItNamesAndTheRootsNameNeither() {
        val read = entries(page(
            kept(1, extra = ""","signedBy":"$rootLine""""),
            kept(2, extra = ""","signedBy":"$unitLine","unit":"dev""""),
            kept(3, extra = ""","signedBy":"$agentLine","unit":"dev","agent":"scout","note":"staffing""""),
            kept(4, extra = ""","signedBy":"$recoveryLine"""")))
        val asked = "asked as \"staffing\""
        assertEquals(listOf(rootLine, unitLine, "agent scout, with key 3f9c-a1b2 of unit dev, marked by the root's node, $asked", recoveryLine), read.map { it.signedBy })
        assertEquals("a root's version names no unit and no agent", listOf(null, null), listOf(read[0].unit, read[0].agent))
        assertEquals("a unit's key names the unit and no agent", listOf("dev", null), listOf(read[1].unit, read[1].agent))
        assertEquals("an agent's key names the unit and the agent", listOf("dev", "scout"), listOf(read[2].unit, read[2].agent))
        assertEquals("the recovery key names neither", listOf(null, null), listOf(read[3].unit, read[3].agent))
        assertFalse("the agent's note is not kept as a field of its own", read.any { it.toString().contains("note=") })
    }

    @Test fun aSignerALineOrAUnitOrAnAgentThatIsGivenEmptyOrNotTextRefusesThePageWhateverTheSignatureIs() {
        for (field in listOf("signedBy", "unit", "agent")) for (bad in listOf("\"\"", "7", "true", "[]", "{}")) for (signature in listOf("valid", "invalid", "notChecked")) {
            val extra = if (signature == "valid" && field != "signedBy") ""","signedBy":"$rootLine","$field":$bad""" else ""","$field":$bad"""
            assertTrue("$field $bad beside $signature", refused(page(kept(1, signature, extra = extra))))
        }
        assertTrue("a blank text once made printable is not a signer", refused(page(kept(1, extra = ""","signedBy":"$rootLine","unit":"   """"))))
        assertTrue("an absent and a null field are not given", Fixture().ask(page(kept(1, extra = ""","signedBy":"$rootLine","unit":null,"agent":null"""))) is HistoryRead.Ready)
        assertTrue("a null signer beside a version that is not valid is not given either", Fixture().ask(page(kept(1, "invalid", extra = ""","signedBy":null"""))) is HistoryRead.Ready)
    }

    @Test fun theUnitAndTheAgentAreIdsAndAValueInAnotherFormRefusesThePageWhateverTheSignatureIs() {
        for (field in listOf("unit", "agent")) for (bad in listOf("Not An Id", "a/b", "dev ", "UPPER", "de\\u202Ex", "-dev", "a".repeat(41), "dev.team")) for (signature in listOf("valid", "invalid")) {
            val extra = if (signature == "valid") ""","signedBy":"$rootLine","$field":"$bad"""" else ""","$field":"$bad""""
            assertTrue("$field '$bad' beside $signature", refused(page(kept(1, signature, extra = extra))))
        }
        val read = entries(page(kept(1, extra = ""","signedBy":"$agentLine","unit":"dev-team","agent":"${"a".repeat(40)}"""")))
        assertEquals(listOf("dev-team", "a".repeat(40)), listOf(read[0].unit, read[0].agent))
    }

    @Test fun aVersionTheNodeDoesNotKeepIsListedAsAGapWithNothingOfAKeptOne() {
        val read = entries(page(kept(1), unkept(2), kept(3, extra = ""","comparedWith":1""")))
        assertEquals(listOf(true, false, true), read.map { it.isKept })
        assertNull(read[1].at); assertNull(read[1].signature); assertNull(read[1].signedBy); assertNull(read[1].follows)
        assertEquals(1L, read[2].comparedWith)
        listOf(""","at":"$day"""", ""","signature":"valid"""", ""","signedBy":"root key x"""", ""","unit":"dev"""", ""","agent":"scout"""", ""","follows":true""", ""","comparedWith":1""").forEach { extra ->
            assertTrue("an unkept version with $extra", refused(page(unkept(1, extra = extra))))
        }
        assertTrue(refused(page(unkept(1, changes = "\"add member carol\""))))
    }

    @Test fun aKeptVersionNeedsItsTimeAndAKnownSignatureWordAndAnUnknownOneRefusesThePage() {
        assertTrue(refused(page("""{"version":1,"isKept":true,"signature":"invalid","changes":[]}""")))
        assertTrue(refused(page("""{"version":1,"isKept":true,"at":"$day","changes":[]}""")))
        for (word in listOf("VALID", "Valid", "ok", "trusted", "", "verified", "notchecked", "not_checked")) {
            assertTrue("signature '$word'", refused(page(kept(1, word))))
            assertTrue("signature '$word' with a key is not valid either", refused(page(kept(1, word, extra = ""","signedBy":"root key ab12""""))))
        }
        assertTrue(refused(page("""{"version":1,"isKept":true,"at":"$day","signature":true,"changes":[]}""")))
    }

    @Test fun theVersionsAreConsecutiveFromTheOneAfterThePageBeforeAndAJumpRefusesThePage() {
        assertTrue(refused(page(kept(2))))
        assertTrue(refused(page(kept(1), kept(3))))
        assertTrue(refused(page(kept(1), kept(1))))
        assertTrue(refused(page(kept(2), kept(1))))
        assertTrue(refused(page(kept(5)), after = 7))
        assertTrue(refused(page(kept(9)), after = 7))
        assertEquals(listOf(8L, 9L), entries(page(kept(8), kept(9)), after = 7).map { it.version })
        assertTrue(refused(page("""{"version":"1","isKept":true,"at":"$day","signature":"invalid","changes":[]}""")))
        assertTrue(refused(page("""{"version":"1","isKept":true,"at":"$day","signature":"valid","signedBy":"root key ab12","changes":[]}""")))
        assertTrue(refused(page("""{"version":1.5,"isKept":true,"at":"$day","signature":"invalid","changes":[]}""")))
        assertTrue(refused(page(kept(0))))
    }

    @Test fun moreOnAnEmptyPageIsRefusedAndMoreIsABooleanOrAbsent() {
        assertTrue(refused(page(more = ""","more":true""")))
        assertTrue(Fixture().ask(page(more = ""","more":false""")) is HistoryRead.Ready)
        assertTrue(Fixture().ask(page()) is HistoryRead.Ready)
        assertTrue(refused(page(kept(1), more = ""","more":"yes"""")))
        assertTrue(((Fixture().ask(page(kept(1), more = ""","more":true"""))) as HistoryRead.Ready).page.more)
        assertFalse(((Fixture().ask(page(kept(1)))) as HistoryRead.Ready).page.more)
    }

    @Test fun aPageIsAtMostTheLimitAskedAndTheChangesOfAVersionAreBounded() {
        assertTrue(Fixture().ask(page(*(1..50).map { kept(it) }.toTypedArray())) is HistoryRead.Ready)
        assertTrue(refused(page(*(1..51).map { kept(it) }.toTypedArray())))
        assertTrue(Fixture().ask(page(kept(1, changes = (1..200).joinToString(",") { "\"c$it\"" }))) is HistoryRead.Ready)
        assertTrue(refused(page(kept(1, changes = (1..201).joinToString(",") { "\"c$it\"" }))))
    }

    @Test fun everyTextTheNodeWroteIsMadePrintableAndCutAndPlain() {
        val read = entries(page(kept(1, extra = ""","signedBy":"root\u202E key"""", changes = "\"ad\\u202Ed member\",\"${"w".repeat(500)}\"")))
        assertEquals("root? key", read[0].signedBy)
        assertEquals("ad?d member", read[0].changes[0])
        assertEquals(200, read[0].changes[1].length)
        assertTrue(refused(page(kept(1, changes = "\"   \""))))
        assertTrue(refused(page(kept(1, changes = "7"))))
    }

    @Test fun aVersionSignedByAnAgentKeepsTheStartOfTheNodesLineWhoseFirstWordNamesTheAgentEvenWhenTheRestIsCut() {
        val long = "agent builder-7, asked: " + "x".repeat(500)
        val read = entries(page(kept(1, extra = ""","signedBy":"$long"""")))
        assertEquals(200, read[0].signedBy!!.length)
        assertTrue("the drawn line starts with the node's own word for who signed", read[0].signedBy!!.startsWith("agent builder-7, asked: "))
        val plain = entries(page(kept(1, extra = ""","signedBy":"agent builder-7 (root key ab12)"""")))
        assertEquals("agent builder-7 (root key ab12)", plain[0].signedBy)
    }

    @Test fun aTimeMustBeATimeAndIsNeverAnotherOne() {
        listOf("", "yesterday", "2026-13-02T09:30:00Z", "2026-11-02T09:30:00", "2026-11-02T09:30:00+09:00", "2026-02-30T09:30:00Z").forEach { bad ->
            assertTrue("time '$bad'", refused(page(kept(1, at = bad))))
        }
        assertTrue(refused(page("""{"version":1,"isKept":true,"at":1762075800,"signature":"invalid","changes":[]}""")))
    }

    @Test fun theComparisonIsAWholeNumberBelowTheVersion() {
        assertTrue(refused(page(kept(1, extra = ""","comparedWith":1"""))))
        assertTrue(refused(page(kept(2), kept(3, extra = ""","comparedWith":4"""))))
        assertTrue(refused(page(kept(1, extra = ""","comparedWith":"0""""))))
        assertTrue(refused(page(kept(1, extra = ""","comparedWith":0"""))))
    }

    @Test fun aRefusalEndsTheAsksOfThatOrgOnlyAndForTheSessionAndASignInEndIsNotARefusal() {
        for (status in listOf(403, 404)) {
            val f = Fixture()
            f.status = status
            assertEquals(HistoryRead.Denied, f.client.read("acme", null))
            f.status = 200
            f.answers["/api/orgs/acme/history?limit=50"] = page()
            assertEquals(HistoryRead.Denied, f.client.read("acme", null))
            assertEquals(1, f.paths.count { it.startsWith("/api/orgs/acme/") })
            f.answers["/api/orgs/globex/history?limit=50"] = page()
            assertTrue(f.client.read("globex", null) is HistoryRead.Ready)
        }
        for (status in listOf(301, 302, 307, 401)) {
            val f = Fixture(); f.status = status
            assertEquals(HistoryRead.Failed(Failure.NOT_ADMITTED), f.client.read("acme", null))
        }
        val f = Fixture(); f.status = 500
        assertEquals(HistoryRead.Failed(Failure.REJECTED), f.client.read("acme", null))
        f.offline = true
        assertEquals(HistoryRead.Failed(Failure.TRANSPORT), f.client.read("acme", null))
    }

    @Test fun theReaderIsThereOnlyForANodeThatServesTheHistory() {
        val viewer = Me(Account("owner", "Owner"), listOf(Org("acme", "Acme", emptyList())), emptyList(), false)
        assertNull(agency.android.client.organization.OrganizationClient(setOf("members", "orgChart"), viewer) { NodeResponse(404, "") }.history)
        val asked = mutableListOf<String>()
        val reader = agency.android.client.organization.OrganizationClient(setOf("history"), viewer) { path -> asked += path; NodeResponse(200, page(kept(1))) }.history
        assertTrue(reader!!.read("acme", null) is HistoryRead.Ready)
        assertEquals(listOf("/api/orgs/acme/history?limit=50"), asked)
    }
}
