package agency.android.organization.tasks

import agency.android.client.organization.*
import agency.android.client.organization.tasks.*
import org.junit.Assert.*
import org.junit.Test

/** Criteria for #2281: missing work is never none; priority comes only from the node. */
class TaskModelTest {
    @Test fun teamsAreScopedToTheSubtreeAndAbsentTeamsRemainNamed() {
        val answer = OrgTasks("acme", listOf(TeamTasks("app", emptyList(), listOf(item("1"))),
            TeamTasks("outside", emptyList(), listOf(item("2")))), setOf("site"))
        val result = scopeTasks(chart(), "root", answer)
        assertEquals(listOf("app", "site", "unknown"), result.teamIds)
        assertEquals(listOf("1"), result.tasks.map { it.item.ref })
        assertEquals(listOf(MissingTasks("site", true), MissingTasks("unknown", false)), result.missing)
        assertTrue(result.hasTeams)
        assertFalse(scopeTasks(chart(), "empty", answer).hasTeams)
    }
    @Test fun fullyReadEmptyAndUnreadAllDoNotShareTheEmptyState() {
        val empty = scopeTasks(chart(), "app", OrgTasks("acme", listOf(TeamTasks("app", emptyList(), emptyList())), emptySet()))
        assertTrue(empty.hasTeams); assertTrue(empty.missing.isEmpty()); assertTrue(empty.tasks.isEmpty())
        val absent = scopeTasks(chart(), "app", OrgTasks("acme", emptyList(), emptySet()))
        assertEquals(listOf(MissingTasks("app", false)), absent.missing)
    }
    @Test fun projectMembershipIsStructuralAndNeverJoinsAcrossTeamsOnTwoNodes() {
        val project = TaskProject(item("P"), listOf(item("1")))
        val a = OrgTasks("acme", listOf(TeamTasks("app", listOf(project), listOf(item("2"))),
            TeamTasks("site", listOf(project), emptyList())), emptySet())
        val scoped = scopeTasks(chart(siteNode = "away"), "root", a)
        assertEquals(listOf("app", "site"), scoped.projects.map { it.team })
        assertEquals(listOf("1", "1", "2"), scoped.tasks.map { it.item.ref }.sorted())
        assertEquals(2, scoped.projects.size)
        assertEquals(listOf("1"), filterTasks(scoped.tasks, TaskFilters(project = TaskKey("app", "P"))).map { it.item.ref })
        assertEquals(listOf("app"), filterTasks(scoped.tasks, TaskFilters(project = TaskKey("app", "P"))).map { it.team })
        assertEquals(listOf("2"), filterTasks(scoped.tasks, TaskFilters(noProject = true)).map { it.item.ref })
    }
    @Test fun aProjectAndATaskSeveralTeamsOfOneNodeListAreOneRowThatNamesThemAll() {
        val shared = TaskProject(item("P", state = "inProgress"), listOf(item("1"), item("2")))
        val partOfIt = TaskProject(item("P", state = "backlog").copy(title = "Epic: other"), listOf(item("2"), item("3")))
        val answer = OrgTasks("acme", listOf(TeamTasks("app", listOf(shared), listOf(item("4"))),
            TeamTasks("site", listOf(partOfIt), listOf(item("4"), item("5")))), emptySet())
        val scoped = scopeTasks(chart(), "root", answer)
        assertEquals("one project, as the first team gave it", listOf(ListedProject("app", shared.copy(item = shared.item.copy(title = "Task P")), listOf("app", "site"))), scoped.projects)
        assertEquals("in the order the nodes first gave them: the project's tasks, then those in no project, team by team", listOf("1", "2", "4", "3", "5"), scoped.tasks.map { it.item.ref })
        assertEquals(listOf(listOf("app"), listOf("app", "site"), listOf("app", "site"), listOf("site"), listOf("site")), scoped.tasks.map { it.teams })
        assertEquals("a task is drawn as the first team that lists it gave it", listOf("app", "app", "app", "site", "site"), scoped.tasks.map { it.team })
        assertEquals(listOf(TaskKey("app", "P"), TaskKey("app", "P"), null, TaskKey("app", "P"), null), scoped.tasks.map { it.project })
        assertEquals("the project's title as the first team gave it", listOf("Task P", "Task P", null, "Task P", null), scoped.tasks.map { it.projectTitle })
        assertEquals(listOf("1", "2", "3"), filterTasks(scoped.tasks, TaskFilters(project = TaskKey("app", "P"))).map { it.item.ref })
        assertEquals(listOf("4", "5"), filterTasks(scoped.tasks, TaskFilters(noProject = true)).map { it.item.ref })
    }
    @Test fun anItemOfATeamWhoseNodeTheChartDoesNotGiveIsSharedWithNoOtherTeam() {
        val project = TaskProject(item("P"), listOf(item("1")))
        val teams = listOf(TeamTasks("app", listOf(project), emptyList()), TeamTasks("site", listOf(project), emptyList()), TeamTasks("blog", listOf(project), emptyList()))
        val board = boardOf(teams) { team -> if (team == "blog") null else "home" }
        assertEquals(listOf("app", "blog"), board.projects.map { it.team })
        assertEquals(listOf(listOf("app", "site"), listOf("blog")), board.projects.map { it.teams })
        assertEquals(listOf("app", "blog"), board.tasks.map { it.team })
        assertEquals("with no node known to any, nothing is shared", 3, boardOf(teams) { null }.projects.size)
    }
    @Test fun aTaskOneTeamHoldsInAProjectAndAnotherInNoneStaysAsTheFirstTeamGaveIt() {
        val inProject = TaskProject(item("P"), listOf(item("1")))
        val board = boardOf(listOf(TeamTasks("app", emptyList(), listOf(item("1"))), TeamTasks("site", listOf(inProject), emptyList()))) { "home" }
        assertNull(board.tasks.single().project)
        assertEquals(listOf("app", "site"), board.tasks.single().teams)
        assertEquals(listOf(TaskKey("site", "P")), board.projects.map { TaskKey(it.team, it.project.item.ref) })
    }
    @Test fun aTeamThatListsAnItemTwiceNamesItOnce() {
        val board = boardOf(listOf(TeamTasks("app", emptyList(), listOf(item("1"), item("1"))))) { "home" }
        assertEquals(listOf("app"), board.tasks.single().teams)
    }
    @Test fun filtersUseEffectivePriorityUnknownMeansNoneAndNamesStayExact() {
        val tasks = listOf(ListedTask("app", item("1", priority = "high", assignee = "Alice")),
            ListedTask("app", item("2", priority = "unknown")), ListedTask("app", item("3")))
        assertEquals(listOf("1"), filterTasks(tasks, TaskFilters(priority = "high", assignee = "Alice")).map { it.item.ref })
        assertEquals(listOf("2", "3"), filterTasks(tasks, TaskFilters(priority = "none", assignee = "none")).map { it.item.ref })
        assertTrue(filterTasks(tasks, TaskFilters(assignee = "alice")).isEmpty())
    }
    @Test fun groupsAreInWebOrderThenStableEffectivePriorityWithUnknownLast() {
        val tasks = listOf(item("low", priority = "low"), item("first", priority = "high"), item("second", priority = "high"),
            item("active", state = "inProgress"), item("done", state = "done"), item("future", state = "unknown"))
            .map { ListedTask("app", it) }
        val groups = taskGroups(tasks)
        assertEquals(listOf("inProgress", "backlog", "done", "unknown"), groups.keys.toList())
        assertEquals(listOf("first", "second", "low"), groups.getValue("backlog").map { it.item.ref })
    }
    @Test fun projectLabelsFollowTheWebWithoutChangingTaskTextOrIdentity() {
        for ((title, shown) in listOf("Epic: feat(ui): Clear screen" to "Clear screen",
            "EPIC: fix!: Clear screen" to "Clear screen",
            "Epic:\u3000feat(ui):\u00a0Clear screen" to "Clear screen", "plan: Clear screen" to "Clear screen",
            "Plan: Clear screen" to "Plan: Clear screen", "Plain title" to "Plain title")) {
            val child = item("child").copy(title = "feat: Preserve the task title")
            val project = TaskProject(item("project").copy(title = title), listOf(child))
            val answer = OrgTasks("acme", listOf(TeamTasks("app", listOf(project), emptyList())), emptySet())
            val scoped = scopeTasks(chart(), "app", answer)
            assertEquals(shown, scoped.projects.single().project.item.title)
            assertEquals(shown, scoped.tasks.single().projectTitle)
            assertEquals(child, scoped.tasks.single().item)
            assertEquals(TaskKey("app", "project"), scoped.tasks.single().project)
            assertEquals(title, answer.teams.single().projects.single().item.title)
        }
    }
    @Test fun projectFiltersUseTheProjectsOwnNodeValuesAndOrder() {
        val a = ListedProject("app", TaskProject(item("p1", state = "backlog", assignee = "Alice"), listOf(item("1", priority = "high"))))
        val b = ListedProject("site", TaskProject(item("p2", state = "inProgress", priority = "high"), emptyList()))
        assertEquals(listOf(b, a), filterProjects(listOf(a, b), TaskFilters()))
        assertEquals(listOf(a), filterProjects(listOf(a, b), TaskFilters(assignee = "Alice")))
        assertEquals(listOf(b), filterProjects(listOf(a, b), TaskFilters(priority = "high")))
    }
}
internal fun item(ref: String, state: String = "backlog", priority: String? = null, assignee: String? = null) =
    TaskItem(ref, "Task $ref", state, priority, assignee, emptyList())
internal fun chart(siteNode: String = "home"): OrganizationChart {
    fun unit(id: String, parent: String?, team: Boolean = false) = ChartUnit(id, id, parent, null,
        if (team) ChartTeam(if (id == "site") siteNode else "home") else null, ChartHolds(0, 0), null, null)
    return OrganizationChart("acme", "Acme", 1, 2, null, null, listOf(unit("root", null), unit("app", "root", true),
        unit("site", "root", true), unit("unknown", "root", true), unit("outside", null, true), unit("empty", null)), emptyList())
}
