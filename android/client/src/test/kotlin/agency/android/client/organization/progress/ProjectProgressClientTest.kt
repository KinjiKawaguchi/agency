package agency.android.client.organization.progress

import agency.android.client.inbox.*
import agency.android.client.node.*
import agency.android.client.about
import agency.android.client.fixture
import agency.android.client.release
import org.junit.Assert.*
import org.junit.Test

/** Criteria for #3155: only an answer the node gave whole is progress to draw; a refusal is no progress, never zeros. */
class ProjectProgressClientTest {
    @Test fun ownerCapabilityAndListedOrgAreAllRequiredWithoutNetwork() {
        for (guest in listOf(true, false)) for (capable in listOf(true, false)) {
            val f = Fixture(guest, capable)
            val answer = f.client.read("acme")
            if (guest || !capable) { assertEquals(ProgressRead.Denied, answer); assertTrue(f.paths.isEmpty()) }
            else { assertTrue(answer is ProgressRead.Ready); assertEquals(listOf("/api/orgs/acme/progress/projects"), f.paths) }
        }
        val f = Fixture()
        assertEquals(ProgressRead.Denied, f.client.read("outside"))
        assertEquals(ProgressRead.Failed(Failure.INVALID_INPUT), f.client.read("../acme"))
        assertTrue(f.paths.isEmpty())
    }

    @Test fun refusalIsRememberedForOnlyThatOrgAndSession() {
        for (status in listOf(403, 404)) {
            val f = Fixture(); f.status = status
            repeat(2) { assertEquals(ProgressRead.Denied, f.client.read("acme")) }
            assertEquals(1, f.paths.size)
            f.status = 200; f.body = ANSWER.replace("\"acme\"", "\"lab\"")
            assertTrue(f.client.read("lab") is ProgressRead.Ready)
            assertEquals(2, f.paths.size)
        }
    }

    @Test fun failuresNeverExposeNodeTextAndCanBeReadAgain() {
        for (status in listOf(302, 401, 429, 500, 503)) {
            val f = Fixture(); f.status = status; f.body = "private node reason"
            val failed = f.client.read("acme")
            assertEquals(ProgressRead.Failed(if (status in listOf(302, 401)) Failure.NOT_ADMITTED else Failure.REJECTED), failed)
            assertFalse(failed.toString().contains("private"))
            f.status = 200; f.body = ANSWER
            assertTrue(f.client.read("acme") is ProgressRead.Ready)
        }
        val f = Fixture(); f.offline = true
        assertEquals(ProgressRead.Failed(Failure.TRANSPORT), f.client.read("acme"))
        f.offline = false
        assertTrue(f.client.read("acme") is ProgressRead.Ready)
    }

    @Test fun readsTheAnswerAsTheNodeGaveIt() {
        val answer = (Fixture().client.read("acme") as ProgressRead.Ready).answer
        assertEquals(ProjectsProgress("acme", "2026-11-24T12:00:00Z", listOf(1, 3, 5, 12, 24),
            listOf(ProjectProgress("app", "app#10", listOf(2, 0, 1, 0, 3), "2026-11-24T11:40:00Z", 4, null)), listOf("site"), emptyList()), answer)
        val f = Fixture(); f.body = ANSWER.replace("\"unavailable\"", "\"cut\":[\"app\"],\"unavailable\"")
        assertEquals(listOf("app"), (f.client.read("acme") as ProgressRead.Ready).answer.cut)
        f.body = ANSWER.replace(PROJECT, "")
        assertEquals(emptyList<ProjectProgress>(), (f.client.read("acme") as ProgressRead.Ready).answer.projects)
    }

    @Test fun aNodeOfAnOlderReleaseGivesNoCountOfTheTasksDoneInTheDayAndTheAnswerIsReadWithoutIt() {
        val f = Fixture(); f.body = ANSWER.replace(",\"doneIn24Hours\":4", "")
        assertNotEquals(ANSWER, f.body)
        val answer = (f.client.read("acme") as ProgressRead.Ready).answer
        assertEquals(listOf(ProjectProgress("app", "app#10", listOf(2, 0, 1, 0, 3), "2026-11-24T11:40:00Z", null, null)), answer.projects)
    }

    @Test fun theTasksDoneInEachWindowAreReadAsGivenAndAreNotGivenWhenTheNodeGivesNone() {
        val f = Fixture(); f.body = ANSWER.replace(PROJECT, SPLIT_PROJECT)
        assertEquals(listOf(ProjectProgress("app", "app#10", listOf(2, 0, 1, 0, 3), "2026-11-24T11:40:00Z", 4, listOf(1, 0, 0, 3, 0))),
            (f.client.read("acme") as ProgressRead.Ready).answer.projects)
        // Given with no sum for the day, the split is read as it is; given by neither, it is not given, and that is not zeros.
        f.body = ANSWER.replace(PROJECT, SPLIT_PROJECT.replace(",\"doneIn24Hours\":4", ""))
        assertEquals(listOf(1, 0, 0, 3, 0), (f.client.read("acme") as ProgressRead.Ready).answer.projects.single().doneCounts)
        f.body = ANSWER
        assertNull((f.client.read("acme") as ProgressRead.Ready).answer.projects.single().doneCounts)
    }

    @Test fun tasksDoneByWindowThatAreNotWhatTheRoutePromisesAreAFailedRead() {
        val bad = mapOf(
            "one count for each window but one" to SPLIT_PROJECT.replace("[1,0,0,3,0]", "[1,0,0,3]"),
            "one count more than there are windows" to SPLIT_PROJECT.replace("[1,0,0,3,0]", "[1,0,0,3,0,0]"),
            "counts that do not add up to the tasks done in the day" to SPLIT_PROJECT.replace("[1,0,0,3,0]", "[1,0,0,2,0]"),
            "counts that add up to more" to SPLIT_PROJECT.replace("[1,0,0,3,0]", "[1,0,0,4,0]"),
            "a count below 0" to SPLIT_PROJECT.replace("[1,0,0,3,0]", "[5,0,0,-1,0]"),
            "a count that is not a whole number" to SPLIT_PROJECT.replace("[1,0,0,3,0]", "[1,0,0,3.0000001,0]"),
            "a count that is not a number" to SPLIT_PROJECT.replace("[1,0,0,3,0]", "[1,0,0,\"3\",0]"),
            "a count above what ten reads of 500 hold" to SPLIT_PROJECT.replace("[1,0,0,3,0]", "[1,0,0,5001,0]"),
            "counts that are not a list" to SPLIT_PROJECT.replace("[1,0,0,3,0]", "4"),
            "counts that are null" to SPLIT_PROJECT.replace("[1,0,0,3,0]", "null"),
        )
        val f = Fixture()
        for ((name, project) in bad) {
            val body = ANSWER.replace(PROJECT, project)
            assertNotEquals(name, ANSWER, body)
            f.body = body
            assertEquals(name, ProgressRead.Failed(Failure.INVALID_RESPONSE), f.client.read("acme"))
        }
    }

    @Test fun anAnswerThatIsNotWhatTheRoutePromisesIsAFailedRead() {
        val bad = mapOf(
            "a count for each window but one" to project("[2,0,1,0]"),
            "a project listed with nothing in any window" to project("[0,0,0,0,0]"),
            "counts that are not a list" to project("6"),
            "a count below 0" to project("[2,0,-1,0,3]"),
            "a count that is not a whole number" to project("[2,0,1.5,0,3]"),
            "a count that is not a number" to project("[2,0,\"1\",0,3]"),
            "a count above what ten reads of 500 hold" to project("[5001,0,0,0,0]"),
            "a count of the tasks done in the day that is null" to ANSWER.replace("\"doneIn24Hours\":4", "\"doneIn24Hours\":null"),
            "a count of the tasks done in the day below 0" to ANSWER.replace("\"doneIn24Hours\":4", "\"doneIn24Hours\":-1"),
            "a count of the tasks done in the day that is not a whole number" to ANSWER.replace("\"doneIn24Hours\":4", "\"doneIn24Hours\":1.5"),
            "a count of the tasks done in the day that is not a number" to ANSWER.replace("\"doneIn24Hours\":4", "\"doneIn24Hours\":\"4\""),
            "a count of the tasks done in the day above what ten reads of 500 hold" to ANSWER.replace("\"doneIn24Hours\":4", "\"doneIn24Hours\":5001"),
            "a last move that is no time" to ANSWER.replace("2026-11-24T11:40:00Z", "yesterday"),
            "a last move with an offset" to ANSWER.replace("2026-11-24T11:40:00Z", "2026-11-24T11:40:00+00:00"),
            "a project with no reference" to ANSWER.replace("\"app#10\"", "\"\""),
            "a reference with a hidden character" to ANSWER.replace("\"app#10\"", "\"app#10\\u200b\""),
            "a project of no team" to ANSWER.replace("{\"team\":\"app\",", "{"),
            "a team that is no id" to ANSWER.replace("{\"team\":\"app\",", "{\"team\":\"../app\","),
            "a project listed twice" to ANSWER.replace(PROJECT, "$PROJECT,$PROJECT"),
            "projects that are not a list" to ANSWER.replace("[$PROJECT]", PROJECT),
            "windows that do not rise" to ANSWER.replace("[1,3,5,12,24]", "[1,3,3,12,24]"),
            "a window of no hours" to ANSWER.replace("[1,3,5,12,24]", "[0,3,5,12,24]"),
            "no windows" to ANSWER.replace("[1,3,5,12,24]", "[]").replace(PROJECT, ""),
            "windows that are not a list" to ANSWER.replace("[1,3,5,12,24]", "24"),
            "a window longer than a week" to ANSWER.replace("[1,3,5,12,24]", "[1,3,5,12,169]").replace(PROJECT, ""),
            "a team left out with no reason" to ANSWER.replace(",\"reason\":\"the team node did not answer\"", ""),
            "a team left out with an empty reason" to ANSWER.replace("the team node did not answer", ""),
            "a team left out with no name" to ANSWER.replace("{\"team\":\"site\",", "{"),
            "teams left out that are not a list" to ANSWER.replace("[{\"team\":\"site\",\"reason\":\"the team node did not answer\"}]", "{}"),
            "a cut that is not a list" to ANSWER.replace("\"unavailable\"", "\"cut\":\"app\",\"unavailable\""),
            "a cut team with no name" to ANSWER.replace("\"unavailable\"", "\"cut\":[\"\"],\"unavailable\""),
            "no time it was made" to ANSWER.replace("\"generatedAt\":\"2026-11-24T12:00:00Z\",", ""),
            "a time it was made that is no time" to ANSWER.replace("2026-11-24T12:00:00Z", "yesterday"),
            "another org" to ANSWER.replace("\"org\":\"acme\"", "\"org\":\"lab\""),
            "no object" to "[]",
            "no JSON" to "not json",
        )
        val f = Fixture()
        for ((name, body) in bad) {
            assertNotEquals(name, ANSWER, body)
            f.body = body
            assertEquals(name, ProgressRead.Failed(Failure.INVALID_RESPONSE), f.client.read("acme"))
        }
    }

    @Test fun aTeamLeftOutOrCutThatIsNoIdFailsTheAnswerWhole() {
        val noIds = listOf("Site", "-site", "si/te", "../site", "si.te", "si te", "x".repeat(41))
        val f = Fixture()
        for (team in noIds) {
            val unavailable = ANSWER.replace("{\"team\":\"site\",", "{\"team\":\"$team\",")
            val cut = ANSWER.replace("\"unavailable\"", "\"cut\":[\"$team\"],\"unavailable\"")
            for ((name, body) in mapOf("an unavailable team $team" to unavailable, "a cut team $team" to cut)) {
                assertNotEquals(name, ANSWER, body)
                f.body = body
                assertEquals(name, ProgressRead.Failed(Failure.INVALID_RESPONSE), f.client.read("acme"))
            }
        }
        f.body = ANSWER.replace("{\"team\":\"site\",", "{\"team\":\"${"x".repeat(40)}\",")
        assertEquals(listOf("x".repeat(40)), (f.client.read("acme") as ProgressRead.Ready).answer.unavailable)
    }

    @Test fun everyGeneratedAnswerIsReadAsGivenAndOneCountOutOfBoundsFailsItWhole() {
        val random = java.util.Random(3155)
        repeat(300) { round ->
            val windows = (1..5).map { it * (1 + random.nextInt(3)) }.runningReduce { sum, next -> sum + next }
            val projects = (0 until random.nextInt(6)).map { index ->
                val counts = windows.map { random.nextInt(6) }.toMutableList().also { if (it.all { one -> one == 0 }) it[0] = 1 }
                val day = random.nextInt(6)
                // The tasks done in the day split over the windows, or no split: a node that does not list projectDoneWindows gives none.
                val split = if (random.nextBoolean()) null else MutableList(windows.size) { 0 }.also { repeat(day) { _ -> it[random.nextInt(it.size)]++ } }
                ProjectProgress(listOf("app", "site", "docs")[index % 3], "repo#${round * 10 + index}", counts.toList(), "2026-11-24T11:00:00Z", day, split)
            }
            val f = Fixture(); f.body = answerOf(windows, projects)
            assertEquals("round $round", ProgressRead.Ready(ProjectsProgress("acme", "2026-11-24T12:00:00Z", windows, projects, emptyList(), emptyList())),
                f.client.read("acme"))
            if (projects.isEmpty()) return@repeat
            val target = random.nextInt(projects.size)
            val broken = projects.mapIndexed { index, one ->
                if (index != target) one
                else one.copy(counts = one.counts.toMutableList().also { it[random.nextInt(it.size)] = if (random.nextBoolean()) -1 else 5001 })
            }
            f.body = answerOf(windows, broken)
            assertEquals("round $round broken", ProgressRead.Failed(Failure.INVALID_RESPONSE), f.client.read("acme"))
        }
    }

    private class Fixture(guest: Boolean = false, capable: Boolean = true) {
        val paths = mutableListOf<String>()
        var status = 200
        var body = ANSWER
        var offline = false
        val client = ProjectProgressClient(if (capable) setOf("projectProgress") else emptySet(),
            Me(Account("alice", "Alice"), listOf(Org("acme", "Acme", listOf(Team("app", "App"))), Org("lab", "Lab", emptyList())), emptyList(), guest)) {
            paths += it
            if (offline) throw NodeFailure(Failure.TRANSPORT)
            NodeResponse(status, body)
        }
    }

    @Test fun nodeClientMakesTheProgressPortThroughTheSameHomeTransport() {
        val calls = mutableListOf<String>()
        val client = NodeClient(NodeTransport { path, _, posted ->
            calls.add(path); assertNull(posted)
            NodeResponse(200, when (path) {
                "/api/about" -> about.replace("deviceCustody", "projectProgress")
                "/api/me" -> fixture("me")
                "/api/orgs/acme/progress/projects" -> ANSWER
                else -> error("Unexpected route")
            })
        }, release)
        assertTrue(client.organizations().unitPage.progress!!.read("acme") is ProgressRead.Ready)
        assertEquals(listOf("/api/about", "/api/me", "/api/orgs/acme/progress/projects"), calls)
    }

    companion object {
        const val PROJECT = """{"team":"app","project":"app#10","counts":[2,0,1,0,3],"lastAt":"2026-11-24T11:40:00Z","doneIn24Hours":4}"""
        const val SPLIT_PROJECT = """{"team":"app","project":"app#10","counts":[2,0,1,0,3],"lastAt":"2026-11-24T11:40:00Z","doneIn24Hours":4,"doneCounts":[1,0,0,3,0]}"""
        const val ANSWER = """{"org":"acme","generatedAt":"2026-11-24T12:00:00Z","windowHours":[1,3,5,12,24],"projects":[$PROJECT],"unavailable":[{"team":"site","reason":"the team node did not answer"}]}"""
        fun project(counts: String) = ANSWER.replace("[2,0,1,0,3]", counts)
        fun answerOf(windows: List<Int>, projects: List<ProjectProgress>): String = """{"org":"acme","generatedAt":"2026-11-24T12:00:00Z","windowHours":$windows,"projects":[""" +
            projects.joinToString(",") { """{"team":"${it.team}","project":"${it.project}","counts":${it.counts},"lastAt":"${it.lastAt}","doneIn24Hours":${it.doneIn24Hours}${it.doneCounts?.let { counts -> ""","doneCounts":$counts""" } ?: ""}}""" } +
            """],"unavailable":[]}"""
    }
}
