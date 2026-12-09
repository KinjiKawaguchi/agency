package agency.android.client.organization.plugins

import agency.android.client.inbox.*
import agency.android.client.node.*
import org.junit.Assert.*
import org.junit.Test

/** The units the tree marks: for the org asked, as the node says, and never from a count of broken rules. */
class OrgMarksClientTest {
    private fun attachment(unit: String, plugin: String = "p", marked: String? = null, broken: String = "1", unknown: String = "0", state: String = "ok") =
        """{"unit":"$unit","plugin":"$plugin","state":"$state","broken":$broken,"unknown":$unknown${marked?.let { ",\"marked\":$it" }.orEmpty()}}"""
    private fun body(org: String = "acme", vararg attachments: String) = """{"org":"$org","attachments":[${attachments.joinToString(",")}]}"""

    private class Fixture(guest: Boolean = false) {
        val paths = mutableListOf<String>()
        var status = 200
        var answers = mutableMapOf<String, String>()
        var offline = false
        private val viewer = Me(Account("owner", "Owner"), listOf(Org("acme", "Acme", emptyList()), Org("globex", "Globex", emptyList())), emptyList(), guest)
        val client = OrgMarksClient(viewer) { path ->
            paths += path
            if (offline) throw NodeFailure(Failure.TRANSPORT)
            NodeResponse(status, answers[path] ?: "")
        }
    }

    @Test fun aGuestAndAnOrgOfNoAccountAreNotAskedAndABadNameIsRefusedBeforeTheNetwork() {
        val guest = Fixture(guest = true)
        assertEquals(MarksRead.Denied, guest.client.read("acme"))
        val f = Fixture()
        assertEquals(MarksRead.Denied, f.client.read("outside"))
        assertEquals(MarksRead.Failed(Failure.INVALID_INPUT), f.client.read("../acme"))
        assertTrue(guest.paths.isEmpty() && f.paths.isEmpty())
    }

    @Test fun onlyAMarkTheNodeGivesMarksAUnit() {
        val f = Fixture()
        f.answers["/api/orgs/acme/plugins"] = body("acme", attachment("a", marked = "true"), attachment("b", marked = "false"), attachment("c"), attachment("d", marked = "null"),
            attachment("e", marked = "\"true\""), attachment("f", marked = "1"), attachment("g", marked = "true", broken = "0"), attachment("h", broken = "40", unknown = "2"))
        assertEquals(MarksRead.Ready("acme", setOf("a", "g")), f.client.read("acme"))
    }

    @Test fun aUnitWithTwoAttachmentsIsMarkedWhenAnyOfThemIs() {
        val f = Fixture()
        f.answers["/api/orgs/acme/plugins"] = body("acme", attachment("a", "p", marked = "false"), attachment("a", "q", marked = "true"))
        assertEquals(MarksRead.Ready("acme", setOf("a")), f.client.read("acme"))
    }

    @Test fun anAnswerIsForTheOrgAskedAndTheSameUnitIdInAnotherOrgIsAnotherUnit() {
        val f = Fixture()
        f.answers["/api/orgs/acme/plugins"] = body("acme", attachment("dev", marked = "true"))
        f.answers["/api/orgs/globex/plugins"] = body("globex")
        assertEquals(MarksRead.Ready("acme", setOf("dev")), f.client.read("acme"))
        assertEquals(MarksRead.Ready("globex", emptySet()), f.client.read("globex"))
        f.answers["/api/orgs/globex/plugins"] = body("acme", attachment("dev", marked = "true"))
        assertEquals(MarksRead.Failed(Failure.INVALID_RESPONSE), f.client.read("globex"))
    }

    @Test fun aRefusalEndsTheAsksOfThatOrgOnlyAndForTheSession() {
        for (status in listOf(403, 404)) {
            val f = Fixture(); f.status = status
            repeat(2) { assertEquals(MarksRead.Denied, f.client.read("acme")) }
            assertEquals(listOf("/api/orgs/acme/plugins"), f.paths)
            f.status = 200; f.answers["/api/orgs/globex/plugins"] = body("globex", attachment("a", marked = "true"))
            assertEquals(MarksRead.Ready("globex", setOf("a")), f.client.read("globex"))
        }
    }

    @Test fun aSignInEndAndAnyOtherFailureAreFailures() {
        for (status in listOf(302, 307, 401)) { val f = Fixture(); f.status = status; assertEquals(MarksRead.Failed(Failure.NOT_ADMITTED), f.client.read("acme")) }
        for (status in listOf(429, 500, 503)) { val f = Fixture(); f.status = status; assertEquals(MarksRead.Failed(Failure.REJECTED), f.client.read("acme")) }
        val f = Fixture(); f.offline = true
        assertEquals(MarksRead.Failed(Failure.TRANSPORT), f.client.read("acme"))
    }

    @Test fun anAnswerOverTheCapOfAttachmentsIsAFailureAndNoPartOfItMarksAUnit() {
        val f = Fixture()
        val within = List(MAX_ATTACHMENTS) { attachment("u$it", marked = "true") }
        f.answers["/api/orgs/acme/plugins"] = body("acme", *within.toTypedArray())
        assertEquals(MAX_ATTACHMENTS, (f.client.read("acme") as MarksRead.Ready).units.size)
        f.answers["/api/orgs/acme/plugins"] = body("acme", *(within + attachment("over", marked = "true")).toTypedArray())
        assertEquals(MarksRead.Failed(Failure.INVALID_RESPONSE), f.client.read("acme"))
    }

    @Test fun anAnswerThatIsNotWhatTheNodeSaysIsAFailure() {
        val f = Fixture()
        val bad = listOf("null", "{}", "[]", "{", body("acme", attachment("a"), attachment("a")), body("acme", attachment("a", broken = "-1")), body("acme", attachment("a", broken = "\"1\"")),
            body("acme", attachment("a", unknown = "1.5")), body("acme", attachment("")), body("acme", attachment("a", state = "")),
            """{"org":"acme","attachments":null}""", """{"org":"acme","attachments":[1]}""", """{"org":"acme","attachments":[{"unit":"a","plugin":"p","state":"ok","broken":1}]}""")
        for (answer in bad) { f.answers["/api/orgs/acme/plugins"] = answer; assertEquals(answer, MarksRead.Failed(Failure.INVALID_RESPONSE), f.client.read("acme")) }
    }
}
