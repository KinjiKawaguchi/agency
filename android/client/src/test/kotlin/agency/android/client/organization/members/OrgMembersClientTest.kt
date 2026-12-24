package agency.android.client.organization.members

import agency.android.client.inbox.*
import agency.android.client.node.*
import java.time.Instant
import org.junit.Assert.*
import org.junit.Test

/** The people of an org as the node says them: for the org asked, only the listed fields, within bounds, with every text made printable and every time read. */
class OrgMembersClientTest {
    private val day = "2026-11-02T09:30:00Z"
    private fun device(id: String = "d1", label: String = "Phone", kind: String = "p256", added: String = day) =
        """{"id":"$id","label":"$label","keyKind":"$kind","addedAt":"$added"}"""
    private fun member(id: String = "alice", label: String = "Alice", role: String = "member", extra: String = "", devices: String = device()) =
        """{"id":"$id","label":"$label","role":"$role","isHosted":false,"devices":[$devices]$extra}"""
    private fun party(id: String = "seat1", label: String = "Seat", topics: String = "\"billing\"", answered: String = "\"alice\"", extra: String = "") =
        """{"id":"$id","label":"$label","askAbout":[$topics],"answeredBy":[$answered]$extra}"""
    private fun body(org: String = "acme", members: String = member(), seats: String = party(), externals: String = "", extra: String = "") =
        """{"org":"$org","members":[$members],"seats":[$seats],"externals":[$externals]$extra}"""

    private class Fixture(guest: Boolean = false) {
        val paths = mutableListOf<String>()
        var status = 200
        val answers = mutableMapOf<String, String>()
        var offline = false
        private val viewer = Me(Account("owner", "Owner"), listOf(Org("acme", "Acme", emptyList()), Org("globex", "Globex", emptyList())), emptyList(), guest)
        val client = OrgMembersClient(viewer) { path ->
            paths += path
            if (offline) throw NodeFailure(Failure.TRANSPORT)
            NodeResponse(status, answers[path] ?: "")
        }
    }

    private fun Fixture.ask(answer: String, org: String = "acme"): MembersRead {
        answers["/api/orgs/$org/members"] = answer
        return client.read(org)
    }
    private fun refused(answer: String): Boolean = Fixture().ask(answer) == MembersRead.Failed(Failure.INVALID_RESPONSE)

    @Test fun aGuestAndAnOrgOfNoAccountAreNotAskedAndABadNameIsRefusedBeforeTheNetwork() {
        val guest = Fixture(guest = true)
        assertEquals(MembersRead.Denied, guest.client.read("acme"))
        val f = Fixture()
        assertEquals(MembersRead.Denied, f.client.read("outside"))
        assertEquals(MembersRead.Failed(Failure.INVALID_INPUT), f.client.read("../acme"))
        assertTrue(guest.paths.isEmpty() && f.paths.isEmpty())
    }

    @Test fun thePeopleAreTheNodesAndTheRouteIsTheOrgs() {
        val f = Fixture()
        val read = f.ask(body(members = member() + "," + member("bob", "Bob", "answerer", ""","department":"ops","hasSignIn":true""", device("d2", "Laptop", "ed25519")),
            externals = party("ext", "Vendor", "\"invoices\",\"scope\"", "")))
        assertEquals(listOf("/api/orgs/acme/members"), f.paths)
        val people = (read as MembersRead.Ready).people
        assertEquals("acme", people.org)
        assertEquals(listOf("alice", "bob"), people.members.map { it.id })
        val bob = people.members[1]
        assertEquals(MemberRole.ANSWERER, bob.role)
        assertEquals("ops", bob.department)
        assertEquals(true, bob.hasSignIn)
        assertEquals(KeyKind.ED25519, bob.devices.single().keyKind)
        assertNull(people.members[0].hasSignIn)
        assertEquals(Instant.parse(day), people.members[0].devices.single().addedAt)
        assertEquals(listOf("billing"), people.seats.single().askAbout)
        assertEquals(listOf("invoices", "scope"), people.externals.single().askAbout)
        assertEquals(emptyList<String>(), people.externals.single().answeredBy)
    }

    @Test fun aClaimLinkIsOfferedOnlyWhereTheNodeSaysItCanMakeOne() {
        fun canInvite(extra: String) = (Fixture().ask(body(extra = extra)) as MembersRead.Ready).people.canInvite
        assertTrue(canInvite(""","canInvite":true"""))
        assertFalse(canInvite(""","canInvite":false"""))
        assertFalse(canInvite(""))
        assertTrue(refused(body(extra = ""","canInvite":"yes"""")))
    }

    @Test fun onlyTheListedFieldsAreReadAndAnExtraOneIsNeverKept() {
        val f = Fixture()
        val read = f.ask(body(members = member(extra = ""","email":"a@b.example","address":"https://node.example/x","key":"AAAA","phone":"+1"""",
            devices = """{"id":"d1","label":"Phone","keyKind":"p256","addedAt":"$day","publicKey":"BBBB"}"""), extra = ""","signInAddress":"https://x.example""""))
        val people = (read as MembersRead.Ready).people
        val text = people.toString()
        listOf("a@b.example", "node.example", "AAAA", "BBBB", "+1", "signInAddress").forEach { assertFalse("$it is not kept", text.contains(it)) }
        assertEquals(setOf("org", "members", "seats", "externals", "held", "nodes", "agents", "unitLabels", "canInvite"), OrgPeople::class.java.declaredFields.filterNot { it.isSynthetic }.map { it.name }.toSet() - setOf("Companion"))
    }

    @Test fun anAnswerIsForTheOrgAskedAndAnotherOrgsAnswerIsRefused() {
        val f = Fixture()
        assertEquals(MembersRead.Failed(Failure.INVALID_RESPONSE), f.ask(body(org = "globex"), "acme"))
        assertTrue(f.ask(body(org = "globex"), "globex") is MembersRead.Ready)
    }

    @Test fun aRefusalEndsTheAsksOfThatOrgOnlyAndForTheSession() {
        for (status in listOf(403, 404)) {
            val f = Fixture()
            f.status = status
            assertEquals(MembersRead.Denied, f.client.read("acme"))
            f.status = 200
            f.answers["/api/orgs/acme/members"] = body()
            assertEquals(MembersRead.Denied, f.client.read("acme"))
            assertEquals(1, f.paths.count { it == "/api/orgs/acme/members" })
            f.answers["/api/orgs/globex/members"] = body("globex")
            assertTrue(f.client.read("globex") is MembersRead.Ready)
        }
    }

    @Test fun aSignInEndAndAnotherStatusAreFailuresAndNeitherIsDenied() {
        for (status in listOf(301, 302, 307, 401)) {
            val f = Fixture()
            f.status = status
            assertEquals(MembersRead.Failed(Failure.NOT_ADMITTED), f.client.read("acme"))
        }
        val f = Fixture()
        f.status = 500
        assertEquals(MembersRead.Failed(Failure.REJECTED), f.client.read("acme"))
        f.offline = true
        assertEquals(MembersRead.Failed(Failure.TRANSPORT), f.client.read("acme"))
    }

    @Test fun anIdMustHaveTheFormOfAnId() {
        listOf("Alice", "-alice", "al ice", "", "a".repeat(41), "../x").forEach { bad ->
            assertTrue("member id '$bad'", refused(body(members = member(id = bad))))
            assertTrue("seat id '$bad'", refused(body(seats = party(id = bad))))
            assertTrue("department '$bad'", refused(body(members = member(extra = ""","department":"$bad""""))))
            assertTrue("answerer '$bad'", refused(body(seats = party(answered = "\"$bad\""))))
            assertTrue("device id '$bad'", refused(body(members = member(devices = device(id = bad)))))
        }
    }

    @Test fun aTimeMustBeATimeAndIsNeverAnotherOne() {
        listOf("", "yesterday", "2026-13-02T09:30:00Z", "2026-11-02 09:30:00Z", "2026-11-02T09:30:00", "2026-11-02T09:30:00+09:00", "0", "2026-02-30T09:30:00Z").forEach { bad ->
            assertTrue("time '$bad'", refused(body(members = member(devices = device(added = bad)))))
        }
        assertTrue(Fixture().ask(body(members = member(devices = device(added = "2026-11-02T09:30:00.123Z")))) is MembersRead.Ready)
        assertTrue(refused(body(members = member(devices = """{"id":"d1","label":"Phone","keyKind":"p256","addedAt":1762075800}"""))))
    }

    @Test fun everyTextSomeoneWroteIsMadePrintableAndCut() {
        val f = Fixture()
        val read = f.ask(body(members = member(label = "Al\\u202Eice", devices = device(label = "Ph\\u0007one")), seats = party(label = "Se\\u200Bat", topics = "\"bill\\u202Eing\"")))
        val people = (read as MembersRead.Ready).people
        assertEquals("Al?ice", people.members.single().label)
        assertEquals("Ph?one", people.members.single().devices.single().label)
        assertEquals("Se?at", people.seats.single().label)
        assertEquals("bill?ing", people.seats.single().askAbout.single())
        val long = "x".repeat(500)
        val cut = (Fixture().ask(body(members = member(label = long), seats = party(topics = "\"$long\""))) as MembersRead.Ready).people
        assertEquals(200, cut.members.single().label.length)
        assertEquals(200, cut.seats.single().askAbout.single().length)
        val wide = "😀".repeat(300)
        val cutWide = (Fixture().ask(body(members = member(label = wide))) as MembersRead.Ready).people
        assertEquals(200, cutWide.members.single().label.codePointCount(0, cutWide.members.single().label.length))
        assertTrue(refused(body(members = member(label = "   "))))
        assertTrue(refused(body(seats = party(topics = "\" \""))))
    }

    @Test fun aRoleAndAKeyKindAreOnesTheClientKnowsAndAFlagIsABoolean() {
        assertTrue(refused(body(members = member(role = "owner"))))
        assertTrue(refused(body(members = member(devices = device(kind = "rsa")))))
        assertTrue(refused(body(members = """{"id":"alice","label":"Alice","role":"member","isHosted":"false","devices":[]}""")))
        assertTrue(refused(body(members = """{"id":"alice","label":"Alice","role":"member","devices":[]}""")))
        assertTrue(refused(body(members = member(extra = ""","hasSignIn":"yes""""))))
        assertTrue(Fixture().ask(body(members = member(extra = ""","hasSignIn":null"""))) is MembersRead.Ready)
    }

    @Test fun everyListIsAListWithinItsBoundAndAnIdIsNotRepeated() {
        assertTrue(refused("""{"org":"acme","members":{},"seats":[],"externals":[]}"""))
        assertTrue(refused("""{"org":"acme","members":[],"externals":[]}"""))
        assertTrue(refused(body(members = member() + "," + member())))
        assertTrue(refused(body(members = member(devices = device() + "," + device()))))
        assertTrue(refused(body(seats = party() + "," + party())))
        assertTrue(refused(body(externals = party("e") + "," + party("e"))))
        val many = (1..1001).joinToString(",") { member("m$it", "M$it") }
        assertTrue(refused(body(members = many)))
        assertTrue(Fixture().ask(body(members = (1..1000).joinToString(",") { member("m$it", "M$it") })) is MembersRead.Ready)
        assertTrue(refused(body(members = member(devices = (1..101).joinToString(",") { device("d$it") }))))
        assertTrue(refused(body(seats = party(topics = (1..21).joinToString(",") { "\"t$it\"" }))))
        assertTrue(refused(body(seats = party(answered = (1..11).joinToString(",") { "\"a$it\"" }))))
        assertTrue(Fixture().ask(body(members = "", seats = "")) is MembersRead.Ready)
    }

    private fun held(id: String = "h1", org: String = "acme", what: String = "add member carol (Carol)", at: String = day, extra: String = "") =
        """{"id":"$id","org":"$org","kind":"addMember","member":"carol","what":"$what","receivedAt":"$at"$extra}"""

    @Test fun theChangesThatWaitForTheRootKeyAreReadWithTheirWordsAndTime() {
        val none = (Fixture().ask(body()) as MembersRead.Ready).people
        assertEquals(emptyList<HeldChange>(), none.held)
        val read = Fixture().ask(body(extra = ""","held":[${held()},${held("h2", what = "add device iPhone for bob", at = "2026-11-03T00:00:00Z")}]"""))
        val people = (read as MembersRead.Ready).people
        assertEquals(listOf("h1", "h2"), people.held.map { it.id })
        assertEquals("add member carol (Carol)", people.held[0].what)
        assertEquals(Instant.parse(day), people.held[0].receivedAt)
        assertEquals(Instant.parse("2026-11-03T00:00:00Z"), people.held[1].receivedAt)
        assertEquals(emptyList<HeldChange>(), ((Fixture().ask(body(extra = ""","held":[]"""))) as MembersRead.Ready).people.held)
    }

    @Test fun aHeldChangeIsOfTheOrgAskedAndKeepsOnlyTheFieldsItsWordsNeed() {
        assertTrue(refused(body(extra = ""","held":[${held(org = "globex")}]""")))
        val kept = ((Fixture().ask(body(extra = ""","held":[${held(extra = ""","device":"d9","label":"Zeta","key":"AAAA","after":3""")}]"""))) as MembersRead.Ready).people.held.single()
        assertEquals("Zeta", kept.fields?.label)
        assertEquals("d9", kept.fields?.device)
        assertFalse("a key the words do not need is not kept", kept.toString().contains("AAAA"))
    }

    @Test fun everyHeldChangeIsCheckedAndTheListIsBoundedAndWithoutRepeats() {
        assertTrue(refused(body(extra = ""","held":{}""")))
        assertTrue(refused(body(extra = ""","held":[${held(id = "")}]""")))
        assertTrue(refused(body(extra = ""","held":[${held(id = "h".repeat(201))}]""")))
        assertTrue(refused(body(extra = ""","held":[${held(what = "")}]""")))
        assertTrue(refused(body(extra = ""","held":[${held(at = "soon")}]""")))
        assertTrue(refused(body(extra = ""","held":[${held(at = "2026-11-02T09:30:00+09:00")}]""")))
        assertTrue(refused(body(extra = ""","held":[{"id":"h1","org":"acme","kind":"addMember","member":"Carol!","what":"x","receivedAt":"$day"}]""")))
        assertTrue(refused(body(extra = ""","held":[{"id":"h1","org":"acme","member":"carol","what":"x","receivedAt":"$day"}]""")))
        assertTrue(refused(body(extra = ""","held":[${held("h1")},${held("h1")}]""")))
        assertTrue(Fixture().ask(body(extra = ""","held":[${(1..200).joinToString(",") { held("h$it") }}]""")) is MembersRead.Ready)
        assertTrue(refused(body(extra = ""","held":[${(1..201).joinToString(",") { held("h$it") }}]""")))
    }

    @Test fun theWordsOfAHeldChangeAreMadePrintableAndCutLikeEveryOtherText() {
        val read = Fixture().ask(body(extra = ""","held":[${held(what = "add\\u202E member")}]"""))
        assertEquals("add? member", (read as MembersRead.Ready).people.held.single().what)
        val long = (Fixture().ask(body(extra = ""","held":[${held(what = "w".repeat(500))}]""")) as MembersRead.Ready).people.held.single().what
        assertEquals(200, long.length)
    }

    @Test fun anAnswerThatIsNotAnObjectOrHasNoOrgIsRefused() {
        assertTrue(refused("[]"))
        assertTrue(refused("{}"))
        assertTrue(refused("""{"org":"","members":[],"seats":[],"externals":[]}"""))
        assertTrue(refused("""{"org":7,"members":[],"seats":[],"externals":[]}"""))
        assertTrue(refused("not json"))
    }
}
