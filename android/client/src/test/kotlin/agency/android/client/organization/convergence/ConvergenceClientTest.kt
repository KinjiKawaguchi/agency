package agency.android.client.organization.convergence

import agency.android.client.inbox.*
import agency.android.client.node.*
import org.junit.Assert.*
import org.junit.Test

/** Only an answer the node gave whole is drawn; a refusal is nothing to show, never a version the app made up (agency#4289). */
class ConvergenceClientTest {
    @Test fun ownerCapabilityAndListedOrgAreAllRequiredWithoutNetwork() {
        for (guest in listOf(true, false)) for (capable in listOf(true, false)) {
            val f = Fixture(guest, capable)
            val answer = f.client.read("acme")
            if (guest || !capable) { assertEquals(ConvergenceRead.Denied, answer); assertTrue(f.paths.isEmpty()) }
            else { assertTrue(answer is ConvergenceRead.Ready); assertEquals(listOf("/api/orgs/acme/convergence"), f.paths) }
        }
        val f = Fixture()
        assertEquals(ConvergenceRead.Denied, f.client.read("outside"))
        assertEquals(ConvergenceRead.Failed(Failure.INVALID_INPUT), f.client.read("../acme"))
        assertTrue(f.paths.isEmpty())
    }

    @Test fun refusalIsRememberedForOnlyThatOrgAndSession() {
        for (status in listOf(403, 404)) {
            val f = Fixture(); f.status = status
            repeat(2) { assertEquals(ConvergenceRead.Denied, f.client.read("acme")) }
            assertEquals(1, f.paths.size)
            f.status = 200; f.body = ANSWER.replace("\"org\":\"acme\"", "\"org\":\"lab\"")
            assertTrue(f.client.read("lab") is ConvergenceRead.Ready)
            assertEquals(2, f.paths.size)
        }
    }

    @Test fun failuresNeverExposeNodeTextAndCanBeReadAgain() {
        for (status in listOf(302, 401, 429, 500, 503)) {
            val f = Fixture(); f.status = status; f.body = "private node reason"
            val failed = f.client.read("acme")
            assertEquals(ConvergenceRead.Failed(if (status in listOf(302, 401)) Failure.NOT_ADMITTED else Failure.REJECTED), failed)
            assertFalse(failed.toString().contains("private"))
            f.status = 200; f.body = ANSWER
            assertTrue(f.client.read("acme") is ConvergenceRead.Ready)
        }
        val f = Fixture(); f.offline = true
        assertEquals(ConvergenceRead.Failed(Failure.TRANSPORT), f.client.read("acme"))
    }

    @Test fun aTeamNamedAsLongAsAnIdMayBeAndOneWithDigitsAndHyphensIsRead() {
        val longest = "a".repeat(40)
        val body = ANSWER.replace("\"team\":\"site\"", "\"team\":\"$longest\"").replace("\"team\":\"docs\"", "\"team\":\"0-docs-2\"")
        val read = Fixture().apply { this.body = body }.client.read("acme") as ConvergenceRead.Ready
        val teams = (read.answer.nodes[1].state as NodeConvergenceState.Read).teams.map { it.team }
        assertEquals(listOf("app", longest, "0-docs-2"), teams)
    }

    @Test fun readsTheAnswerAsTheNodeGaveIt() {
        val answer = (Fixture().client.read("acme") as ConvergenceRead.Ready).answer
        assertEquals(OrgConvergence("acme", NewestVersion(7, "2026-12-13T09:00:00Z"), listOf(
            ConvergenceNode("https://home.example", "Home", true, NodeConvergenceState.Read(7, "2026-12-13T09:00:00Z", false, listOf(
                TeamConvergence("app", TeamState.Running(7))))),
            ConvergenceNode("https://lab.example", "Lab", false, NodeConvergenceState.Read(6, null, true, listOf(
                TeamConvergence("app", TeamState.Running(null)), TeamConvergence("site", TeamState.NotStarted), TeamConvergence("docs", TeamState.NotConfigured)))),
            ConvergenceNode("https://gone.example", "Gone", false, NodeConvergenceState.Unreachable("It did not answer.", ReasonCode.COULD_NOT_REACH)),
            ConvergenceNode("https://old.example", "Old", false, NodeConvergenceState.NotOffered("0.4.1")))), answer)
    }

    @Test fun whatAnotherNodeWroteIsMadePrintableAndOnOneLine() {
        val f = Fixture()
        f.body = ANSWER.replace("\"label\":\"Lab\"", "\"label\":\"La\\u202Eb\"").replace("0.4.1", "0.\\u200B4")
            .replace("It did not answer.", "A very long sentence. ".repeat(40))
        val nodes = (f.client.read("acme") as ConvergenceRead.Ready).answer.nodes
        assertEquals("La?b", nodes[1].label)
        assertEquals("0.?4", (nodes[3].state as NodeConvergenceState.NotOffered).release)
        val reason = (nodes[2].state as NodeConvergenceState.Unreachable).reason
        assertTrue(reason.length <= 201 && reason.endsWith("…") && !reason.contains('\n'))
    }

    @Test fun aReasonCodeOrATeamStateThisAppDoesNotKnowIsKeptAsUnknownAndNotRefused() {
        val f = Fixture()
        f.body = ANSWER.replace("\"code\":\"couldNotReach\"", "\"code\":\"somethingNew\"").replace("\"state\":\"notStarted\"", "\"state\":\"paused\"")
        val nodes = (f.client.read("acme") as ConvergenceRead.Ready).answer.nodes
        assertEquals(ReasonCode.UNKNOWN, (nodes[2].state as NodeConvergenceState.Unreachable).code)
        assertEquals(TeamState.Unknown, (nodes[1].state as NodeConvergenceState.Read).teams[1].state)
    }

    @Test fun aVersionIsAWholeNumberUpToTheLargestTheWebReads() {
        val f = Fixture()
        f.body = ANSWER.replace("\"version\":7,\"since\"", "\"version\":9007199254740991,\"since\"")
        assertEquals(9_007_199_254_740_991L, (f.client.read("acme") as ConvergenceRead.Ready).answer.newest.version)
        f.body = ANSWER.replace("\"version\":7,\"since\"", "\"version\":0,\"since\"")
        assertEquals(0L, (f.client.read("acme") as ConvergenceRead.Ready).answer.newest.version)
    }

    @Test fun anAnswerThatIsNotWhatTheRouteDescribesIsAFailedRead() {
        val bad = mapOf(
            "another org" to ANSWER.replace("\"org\":\"acme\"", "\"org\":\"lab\""),
            "no newest" to ANSWER.replace("\"newest\":{\"version\":7,\"since\":\"2026-12-13T09:00:00Z\"},", ""),
            "a newest that is not an object" to ANSWER.replace("{\"version\":7,\"since\":\"2026-12-13T09:00:00Z\"}", "7"),
            "a newest version below 0" to ANSWER.replace("\"version\":7,\"since\"", "\"version\":-1,\"since\""),
            "a newest version that is not whole" to ANSWER.replace("\"version\":7,\"since\"", "\"version\":7.5,\"since\""),
            "a newest version that is text" to ANSWER.replace("\"version\":7,\"since\"", "\"version\":\"7\",\"since\""),
            "a newest version past the largest" to ANSWER.replace("\"version\":7,\"since\"", "\"version\":9007199254740992,\"since\""),
            "an empty time of the newest" to ANSWER.replace("\"since\":\"2026-12-13T09:00:00Z\"}", "\"since\":\"\"}"),
            "nodes that are not a list" to ANSWER.replace(Regex("\"nodes\":\\[.*\\]\\}$"), "\"nodes\":7}"),
            "a node with no label" to ANSWER.replace("\"label\":\"Home\"", "\"label\":\"\""),
            "a node with no origin" to ANSWER.replace("\"origin\":\"https://home.example\",", ""),
            "a node with no home flag" to ANSWER.replace("\"isHome\":true,", ""),
            "a node of a state it has none of" to ANSWER.replace("\"state\":\"notOffered\"", "\"state\":\"asleep\""),
            "a node that answered with no late flag" to ANSWER.replace("\"isLate\":true,", ""),
            "a late flag that is text" to ANSWER.replace("\"isLate\":true", "\"isLate\":\"true\""),
            "a node that answered with no version" to ANSWER.replace("\"version\":7,\"tookAt\"", "\"tookAt\""),
            "a node with no teams list" to ANSWER.replace("\"teams\":[{\"team\":\"app\",\"state\":\"running\",\"applied\":7}]", "\"teams\":4"),
            "a team with no name" to ANSWER.replace("{\"team\":\"site\",", "{"),
            "a team whose name is not an id" to ANSWER.replace("\"team\":\"site\"", "\"team\":\"Site\""),
            "a team whose name starts with a hyphen" to ANSWER.replace("\"team\":\"site\"", "\"team\":\"-site\""),
            "a team whose name is longer than an id" to ANSWER.replace("\"team\":\"site\"", "\"team\":\"${"a".repeat(41)}\""),
            "a team whose name has a space" to ANSWER.replace("\"team\":\"site\"", "\"team\":\"my site\""),
            "a team with an empty name" to ANSWER.replace("\"team\":\"site\"", "\"team\":\"\""),
            "an applied version below 0" to ANSWER.replace("\"applied\":7", "\"applied\":-2"),
            "an unreachable node with no reason" to ANSWER.replace("\"reason\":\"It did not answer.\",", ""),
            "an unreachable node with an empty reason" to ANSWER.replace("It did not answer.", ""),
            "an unreachable node with no code" to ANSWER.replace(",\"code\":\"couldNotReach\"", ""),
            "a node not offered with no release" to ANSWER.replace("\"release\":\"0.4.1\"", "\"release\":\"\""),
            "no object" to "[]",
            "no JSON" to "not json",
        )
        val f = Fixture()
        for ((name, body) in bad) {
            assertNotEquals(name, ANSWER, body)
            f.body = body
            assertEquals(name, ConvergenceRead.Failed(Failure.INVALID_RESPONSE), f.client.read("acme"))
        }
    }

    private class Fixture(guest: Boolean = false, capable: Boolean = true) {
        val paths = mutableListOf<String>()
        var status = 200
        var body = ANSWER
        var offline = false
        val client = ConvergenceClient(if (capable) setOf("convergence") else emptySet(),
            Me(Account("alice", "Alice"), listOf(Org("acme", "Acme", listOf(Team("app", "App"))), Org("lab", "Lab", emptyList())), emptyList(), guest)) {
            paths += it
            if (offline) throw NodeFailure(Failure.TRANSPORT)
            NodeResponse(status, body)
        }
    }

    private companion object {
        /** The four ways a node is shown: up to date, late with teams in each state, unreachable with a code, and not offering the read. */
        const val ANSWER = "{\"org\":\"acme\",\"newest\":{\"version\":7,\"since\":\"2026-12-13T09:00:00Z\"},\"nodes\":[" +
            "{\"node\":{\"origin\":\"https://home.example\",\"label\":\"Home\"},\"isHome\":true,\"state\":\"read\",\"version\":7,\"tookAt\":\"2026-12-13T09:00:00Z\",\"isLate\":false," +
            "\"teams\":[{\"team\":\"app\",\"state\":\"running\",\"applied\":7}]}," +
            "{\"node\":{\"origin\":\"https://lab.example\",\"label\":\"Lab\"},\"isHome\":false,\"state\":\"read\",\"version\":6,\"isLate\":true," +
            "\"teams\":[{\"team\":\"app\",\"state\":\"running\"},{\"team\":\"site\",\"state\":\"notStarted\"},{\"team\":\"docs\",\"state\":\"notConfigured\"}]}," +
            "{\"node\":{\"origin\":\"https://gone.example\",\"label\":\"Gone\"},\"isHome\":false,\"state\":\"unreachable\",\"reason\":\"It did not answer.\",\"code\":\"couldNotReach\"}," +
            "{\"node\":{\"origin\":\"https://old.example\",\"label\":\"Old\"},\"isHome\":false,\"state\":\"notOffered\",\"release\":\"0.4.1\"}]}"
    }
}
