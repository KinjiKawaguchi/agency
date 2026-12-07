package agency.android.client.organization.tasks

import agency.android.client.inbox.*
import agency.android.client.node.*
import org.junit.Assert.*
import org.junit.Test

/** Criteria for #2281: only a read answer can stand for an empty board. */
class UnitTasksClientTest {
    @Test fun ownerCapabilityAndListedOrgAreAllRequiredWithoutNetwork() {
        for (guest in listOf(true, false)) for (capable in listOf(true, false)) {
            val f = TasksFixture(guest, capable)
            val answer = f.reader.read("acme")
            if (guest || !capable) { assertEquals(TasksRead.Denied, answer); assertTrue(f.paths.isEmpty()) }
            else { assertTrue(answer is TasksRead.Ready); assertEquals(listOf("/api/orgs/acme/tickets"), f.paths) }
        }
        val f = TasksFixture()
        assertEquals(TasksRead.Denied, f.reader.read("outside"))
        assertEquals(TasksRead.Failed(Failure.INVALID_INPUT), f.reader.read("../acme"))
        assertTrue(f.paths.isEmpty())
    }
    @Test fun refusalIsRememberedForOnlyThatOrgAndSession() {
        for (status in listOf(403, 404)) {
            val f = TasksFixture(); f.status = status
            repeat(2) { assertEquals(TasksRead.Denied, f.reader.read("acme")) }
            assertEquals(1, f.paths.size)
            f.status = 200; f.body = tasksBody().replace("acme", "other")
            assertTrue(f.reader.read("other") is TasksRead.Ready)
            assertEquals(2, f.paths.size)
        }
    }
    @Test fun failuresNeverExposeNodeTextAndCanBeRetried() {
        for (status in listOf(302, 401, 429, 500, 503)) {
            val f = TasksFixture(); f.status = status; f.body = "private node reason"
            assertEquals(TasksRead.Failed(if (status in listOf(302, 401)) Failure.NOT_ADMITTED else Failure.REJECTED), f.reader.read("acme"))
            f.status = 200; f.body = tasksBody()
            assertTrue(f.reader.read("acme") is TasksRead.Ready)
        }
        val f = TasksFixture(); f.offline = true
        assertEquals(TasksRead.Failed(Failure.TRANSPORT), f.reader.read("acme"))
    }
    @Test fun emptyBoardsMissingTeamsAndFutureValuesStayDistinct() {
        val f = TasksFixture()
        val a = (f.reader.read("acme") as TasksRead.Ready).answer
        assertEquals(listOf("app"), a.teams.map { it.team }); assertEquals(setOf("site"), a.unavailable)
        val task = a.teams.single().withoutProject.single()
        assertEquals("unknown", task.status); assertEquals("unknown", task.priority)
        assertEquals("A?B", task.title); assertEquals("Owner?A", task.assignee)
        f.body = tasksBody(items = "")
        assertTrue((f.reader.read("acme") as TasksRead.Ready).answer.teams.single().withoutProject.isEmpty())
    }
    @Test fun wrongScopeMalformedAndAmbiguousAnswersAreFailures() {
        val f = TasksFixture()
        val good = tasksBody()
        val team = """{"org":"acme","team":"app","generatedAt":"now","epics":[],"withoutEpic":[]}"""
        val bad = listOf("null", "{}", "[]", "{", good.replace("acme", "other"),
            good.replace("\"org\":\"acme\",\"team\"", "\"org\":\"other\",\"team\""),
            good.replace("\"teams\":[", "\"teams\":[" + team + ","),
            good.replace("\"team\":\"site\"", "\"team\":\"app\""),
            tasksBody(items = "$ticket,$ticket"), good.replace("\"pullRequests\":[]", "\"pullRequests\":null"),
            good.replace("\"ref\":\"#1\"", "\"ref\":\"#1\\n\""), good.replace("\"title\":\"A\\nB\"", "\"title\":7"))
        for (body in bad) { f.body = body; assertEquals(body, TasksRead.Failed(Failure.INVALID_RESPONSE), f.reader.read("acme")) }
        f.body = good; assertTrue(f.reader.read("acme") is TasksRead.Ready)
    }
    @Test fun boundsAndPullRequestIdentityAreCheckedBeforeRendering() {
        val f = TasksFixture()
        val pull = """{"repo":"acme/app","number":1,"title":"Change"}"""
        for (body in listOf(tasksBody(items = ticket.replace("#1", "x".repeat(201))),
            tasksBody(items = ticket.replace("A\\nB", "x".repeat(201))),
            tasksBody(items = ticket.replace("Owner\\nA", "x".repeat(201))),
            tasksBody(items = ticket.replace("\"pullRequests\":[]", "\"pullRequests\":[$pull,$pull]")),
            tasksBody(items = ticket.replace("\"pullRequests\":[]", "\"pullRequests\":[${pull.replace(":1,", ":0,")}]")),
            tasksBody(items = ticket.replace("\"pullRequests\":[]", "\"pullRequests\":[${pull.replace(":1,", ":1.5,")}]")))) {
            f.body = body; assertEquals(TasksRead.Failed(Failure.INVALID_RESPONSE), f.reader.read("acme"))
        }
    }
}

internal const val ticket = """{"ref":"#1","title":"A\nB","status":"future","effectivePriority":"future","assignee":"Owner\nA","pullRequests":[]}"""
internal fun tasksBody(items: String = ticket) = """{"org":"acme","generatedAt":"now","teams":[{"org":"acme","team":"app","generatedAt":"now","epics":[],"withoutEpic":[$items]}],"unavailable":[{"team":"site","reason":"offline"}]}"""
internal class TasksFixture(guest: Boolean = false, capable: Boolean = true) {
    val paths = mutableListOf<String>()
    var status = 200
    var body = tasksBody()
    var offline = false
    private val viewer = Me(Account("owner", "Owner"), listOf(Org("acme", "Acme", emptyList()), Org("other", "Other", emptyList())), emptyList(), guest)
    val reader = UnitTasksClient(if (capable) setOf("tickets") else emptySet(), viewer) { path ->
        paths.add(path)
        if (offline) throw NodeFailure(Failure.TRANSPORT)
        NodeResponse(status, body)
    }
}
