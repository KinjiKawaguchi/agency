package agency.android.organization.state

import kotlin.coroutines.EmptyCoroutineContext
import agency.android.client.node.Failure
import agency.android.client.organization.*
import agency.android.client.organization.state.*
import agency.android.client.organization.tasks.TaskItem
import agency.android.client.organization.tasks.TeamTasks
import agency.android.client.reading.Reading
import agency.android.inbox.InboxTheme
import agency.android.organization.*
import androidx.compose.runtime.*
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.unit.dp
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** Criteria for #2267. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class UnitPageTest {
    @get:Rule val compose = createComposeRule()
    @Test fun phoneNameOpensStateAndBackReturnsToTreeWhileFoldDoesNotNavigate() {
        compose.setContent { InboxTheme { OrganizationBrowser(ready(), {}, UnitPageReads(EmptyStates), EmptyCoroutineContext) } }
        compose.onNodeWithContentDescription("Fold Product").performClick()
        compose.onNodeWithTag("unit-page").assertDoesNotExist()
        compose.onNodeWithText("Product").performClick()
        compose.onNodeWithTag("unit-page").assertExists()
        compose.onNodeWithTag("org-tree").assertDoesNotExist()
        compose.onNodeWithText("State").assertIsSelected()
        val layout = mutableListOf<androidx.compose.ui.text.TextLayoutResult>()
        compose.onNodeWithText("State").performSemanticsAction(androidx.compose.ui.semantics.SemanticsActions.GetTextLayoutResult) { it(layout) }
        assertEquals(1, layout.single().lineCount)
        listOf("Tasks", "Budget", "Results").forEach { compose.onNodeWithText(it).assertDoesNotExist() }
        compose.onNodeWithText("Targets").assertExists()
        compose.onNodeWithText("Units").performClick()
        compose.onNodeWithTag("org-tree").assertExists()
    }
    @Test @Config(qualifiers = "en-w1200dp-h900dp") fun wideNameKeepsTreeBesideTheUnitPage() {
        compose.setContent { InboxTheme { OrganizationBrowser(ready(), {}, UnitPageReads(EmptyStates), EmptyCoroutineContext) } }
        compose.onNodeWithText("Product").performClick()
        val tree = compose.onNodeWithTag("org-tree").fetchSemanticsNode().boundsInRoot
        val page = compose.onNodeWithTag("unit-page").fetchSemanticsNode().boundsInRoot
        assertTrue(tree.right <= page.left)
        compose.onNodeWithText("Units").assertDoesNotExist()
    }
    @Test fun pendingOrFailedEventsNeverClaimNothingHappenedAndDeniedHasNoRetryLoop() {
        var flows by mutableStateOf(mapOf("App" to FlowReading()))
        compose.setContent { InboxTheme { UnitStatePanel(sample(), "Product", emptyMap(), flows) } }
        compose.onNodeWithTag("unit-events-loading").assertExists()
        compose.onNodeWithText("Nothing has happened in this unit yet.").assertDoesNotExist()
        compose.runOnIdle { flows = mapOf("App" to FlowReading().answered(UnitRead.Failed(Failure.TRANSPORT))) }
        compose.onNodeWithText("What happened in App cannot be read yet.").assertExists()
        compose.onNodeWithText("Nothing has happened in this unit yet.").assertDoesNotExist()
        compose.runOnIdle { flows = mapOf("App" to FlowReading().answered(UnitRead.Ready(emptyPage))) }
        compose.onNodeWithText("Nothing has happened in this unit yet.").assertExists()
    }
    @Test fun theSeatsOfTheUnitStandUnderItsHeadAsNamesThatOpenNothingAndSayOnALongPressThatNoOneHasJoined() {
        val chart = sample().copy(seats = listOf(ChartSeat("dan", "Dan", "Product"), ChartSeat("eve", "Eve", "App"), ChartSeat("fay", "Fay", null)))
        compose.setContent { InboxTheme { UnitPageFrame(chart, "Product", false, {}) {} } }
        compose.onNodeWithContentDescription("Dan, not yet joined").assertExists().assertHasNoClickAction().assertHeightIsAtLeast(48.dp)
        compose.onNodeWithContentDescription("Eve, not yet joined").assertDoesNotExist()
        compose.onNodeWithContentDescription("Fay, not yet joined").assertDoesNotExist()
        compose.onNodeWithText("Not yet joined").assertDoesNotExist()
        compose.onNodeWithContentDescription("Dan, not yet joined").performTouchInput { longClick() }
        compose.onNodeWithText("Not yet joined").assertExists()
    }
    @Test fun aChartThatDoesNotSayTheSeatsDrawsNoSeatRow() {
        compose.setContent { InboxTheme { UnitPageFrame(sample(), "Product", false, {}) {} } }
        compose.onNodeWithContentDescription("not yet joined", substring = true).assertDoesNotExist()
    }
    @Test fun noAgentIsDifferentFromAnAgentWhoseStateCannotBeRead() {
        val chart = sample().copy(members = listOf(ChartMember("a", "Reviewer", ChartMemberKind.AGENT,
            null, "App", null, emptyList(), "App")))
        compose.setContent { InboxTheme { UnitStatePanel(chart, "Product", mapOf("App" to UnitRead.Denied), emptyMap()) } }
        compose.onNodeWithText("Reviewer").assertExists().assertHasNoClickAction()
        compose.onNodeWithText("Its state cannot be read").assertExists()
        compose.onNodeWithText("No agent gives a state.").assertDoesNotExist()
    }
    @Test fun theHeadRowOpensTheirPageAndBackReturnsToTheUnitPage() {
        val chart = sample().copy(units = listOf(unit("Product").copy(head = "boss"), unit("App", "Product").copy(team = ChartTeam("node"))),
            members = listOf(ChartMember("a", "Reviewer", ChartMemberKind.AGENT, null, "App", "boss", emptyList(), "App"),
                ChartMember("boss", "Boss", ChartMemberKind.PERSON, "member", "Product", null, listOf("Product"), null)))
        val read = Reading.Complete(listOf(OrganizationBranch(OrganizationRef("acme", "Acme", isRoot = true), Reading.Complete(ChartRead.Ready(chart)))))
        compose.setContent { InboxTheme { OrganizationBrowser(read, {}, UnitPageReads(EmptyStates), EmptyCoroutineContext) } }
        compose.onNodeWithText("Product").performClick()
        compose.onNodeWithText("Head: Boss").performClick()
        compose.onNodeWithTag("member-page").assertExists()
        compose.onNodeWithTag("unit-page").assertDoesNotExist()
        compose.onNodeWithText("Org changes", substring = true).assertDoesNotExist()
        compose.onNodeWithText("‹ Product").performClick()
        compose.onNodeWithTag("unit-page").assertExists()
        compose.onNodeWithTag("member-page").assertDoesNotExist()
    }
    @Test fun theViewersOwnPageDrawsTheRootKeyOnlyWhereTheOrgsNodeSaysItHoldsIt() {
        val chart = sample().copy(viewer = "boss", units = listOf(unit("Product").copy(head = "boss"), unit("App", "Product")),
            members = listOf(ChartMember("boss", "Boss", ChartMemberKind.PERSON, "member", "Product", null, listOf("Product"), null)))
        fun read(isRoot: Boolean?) = Reading.Complete(listOf(OrganizationBranch(OrganizationRef("acme", "Acme", isRoot),
            Reading.Complete(ChartRead.Ready(chart)))))
        var current by mutableStateOf(read(true))
        compose.setContent { InboxTheme { OrganizationBrowser(current, {}, UnitPageReads(EmptyStates), EmptyCoroutineContext) } }
        compose.onNodeWithText("Product").performClick()
        compose.onNodeWithText("Head: Boss").performClick()
        compose.onNodeWithText("Decides: Requests addressed to them").assertExists()
        compose.onNodeWithText("Org changes: The root key (this node)").assertExists()
        for (isRoot in listOf(false, null)) {
            compose.runOnIdle { current = read(isRoot) }
            compose.onNodeWithText("Decides: Requests addressed to them").assertExists()
            compose.onNodeWithText("Org changes", substring = true).assertDoesNotExist()
        }
    }

    @Test fun theAgentsPageReadsItsTeamThroughTheCarrierOfTheUnitPageFromSixHoursBack() {
        val chart = sample().copy(members = listOf(ChartMember("a", "Reviewer", ChartMemberKind.AGENT, null, "App", null, emptyList(), "App")))
        val asked = java.util.Collections.synchronizedList(mutableListOf<String>())
        val states = object : UnitStates {
            override fun view(org: String, team: String) = teamViewOf(agents = { asked += "agents $org/$team"; UnitRead.Ready(emptyList()) })
            override fun activity(org: String, team: String, since: String): UnitRead<ActivityPage> { asked += "activity $org/$team $since"; return UnitRead.Ready(emptyPage) }
        }
        val read = Reading.Complete(listOf(OrganizationBranch(OrganizationRef("acme", "Acme"), Reading.Complete(ChartRead.Ready(chart)))))
        compose.setContent { InboxTheme { OrganizationBrowser(read, {}, UnitPageReads(states), EmptyCoroutineContext) } }
        compose.onNodeWithText("Product").performClick()
        compose.onNodeWithText("Reviewer").performClick()
        compose.onNodeWithTag("member-page").assertExists()
        // The unit page starts its activity an hour back; the member's page, six hours back: this read is the member page's.
        val sixHoursBack = { line: String -> line.startsWith("activity acme/App ") &&
            java.time.Duration.between(java.time.Instant.parse(line.substringAfterLast(' ')), java.time.Instant.now()).toMinutes() in 355..365 }
        compose.waitUntil(5_000) { synchronized(asked) { asked.any(sixHoursBack) } }
        assertTrue(synchronized(asked) { asked.all { it.startsWith("agents acme/App") || it.startsWith("activity acme/App ") } })
    }

    @Test fun aPersonsPageReadsThePeopleOfItsTeamThroughTheCarrierWithTheViewerOfItsOwnOrg() {
        val asked = java.util.Collections.synchronizedList(mutableListOf<String>())
        val states = object : UnitStates {
            override fun view(org: String, team: String) = teamViewOf(
                agents = { asked += "agents $org/$team"; UnitRead.Ready(emptyList()) },
                people = { viewer -> asked += "people $org/$team/$viewer"; UnitRead.Ready(emptyList()) },
            )
            override fun activity(org: String, team: String, since: String): UnitRead<ActivityPage> = UnitRead.Ready(emptyPage)
        }
        fun branch(org: String, unitId: String, person: String, viewer: String) = OrganizationBranch(OrganizationRef(org, org),
            Reading.Complete(ChartRead.Ready(chart(org, listOf(unit(unitId).copy(head = person, team = ChartTeam("node")))).copy(viewer = viewer,
                members = listOf(ChartMember(person, person, ChartMemberKind.PERSON, "member", unitId, null, listOf(unitId), unitId))))))
        val read = Reading.Complete(listOf(branch("acme", "Product", "boss", "boss"), branch("lab", "Platform", "dana", "lab-boss")))
        compose.setContent { InboxTheme { OrganizationBrowser(read, {}, UnitPageReads(states), EmptyCoroutineContext) } }
        compose.onNodeWithText("Platform").performClick()
        compose.onNodeWithText("Head: dana").performClick()
        compose.onNodeWithTag("member-page").assertExists()
        compose.waitUntil(5_000) { synchronized(asked) { asked.any { it.startsWith("people") } } }
        // The viewer is the one of the chart of the page's org; the unit page's own read (of its agents) happened before and is not the person page's.
        assertEquals(setOf("people lab/Platform/lab-boss"), synchronized(asked) { asked.filter { it.startsWith("people") }.toSet() })
    }

    @Test fun aTaskAMemberHoldsOpensTheTasksOfItsTeamNarrowedToTheNameTheTeamGivesThem() {
        val chart = sample().copy(members = listOf(ChartMember("a", "Reviewer", ChartMemberKind.AGENT, null, "App", null, emptyList(), "App")))
        val states = object : UnitStates {
            override fun view(org: String, team: String) = teamViewOf(agents = { UnitRead.Ready(listOf(AgentState("a", "reviewer-rt", "working", null, ""))) })
            override fun activity(org: String, team: String, since: String) = UnitRead.Ready(emptyPage)
        }
        val board = TeamTasks("App", emptyList(), listOf(TaskItem("t1", "Do one", "next", null, "reviewer-rt", emptyList()),
            TaskItem("t2", "Do two", "next", null, "someone", emptyList())))
        val tasks = agency.android.client.organization.tasks.UnitTasks { agency.android.client.organization.tasks.TasksRead.Ready(
            agency.android.client.organization.tasks.OrgTasks("acme", listOf(board), emptySet())) }
        val read = Reading.Complete(listOf(OrganizationBranch(OrganizationRef("acme", "Acme"), Reading.Complete(ChartRead.Ready(chart)))))
        compose.setContent { InboxTheme { OrganizationBrowser(read, {}, UnitPageReads(states, tasks = tasks), EmptyCoroutineContext) } }
        compose.onNodeWithText("Product").performClick()
        compose.onNodeWithText("Reviewer").performClick()
        compose.waitUntil(5_000) { compose.onAllNodesWithText("Do one").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithText("Do one").performClick()
        compose.waitUntil(5_000) { compose.onAllNodesWithTag("member-page").fetchSemanticsNodes().isEmpty() }
        compose.onNodeWithText("Do one").assertExists()
        compose.onNodeWithText("Do two").assertDoesNotExist()
        assertTrue(compose.onAllNodesWithText("reviewer-rt").fetchSemanticsNodes().isNotEmpty())
    }

    @Test fun anAgentRowOpensItsPage() {
        val chart = sample().copy(members = listOf(ChartMember("a", "Reviewer", ChartMemberKind.AGENT, null, "App", null, emptyList(), "App")))
        val reads = mapOf("App" to UnitRead.Ready(listOf(AgentState("a", "Reviewer", "working", null, ""))))
        val opened = mutableListOf<String>()
        compose.setContent { InboxTheme { UnitStatePanel(chart, "Product", reads, emptyMap(), null) { opened += it } } }
        compose.onNodeWithText("Reviewer").performClick()
        assertEquals(listOf("a"), opened)
    }
    private fun ready() = Reading.Complete(listOf(OrganizationBranch(OrganizationRef("acme", "Acme"),
        Reading.Complete(ChartRead.Ready(sample())))))
    private fun sample() = chart().copy(units = listOf(unit("Product"), unit("App", "Product").copy(team = ChartTeam("node"))))
    private object EmptyStates : UnitStates {
        override fun view(org: String, team: String) = teamViewOf(agents = { UnitRead.Ready(emptyList()) })
        override fun activity(org: String, team: String, since: String) = UnitRead.Ready(emptyPage)
    }
    companion object { val emptyPage = ActivityPage("2026-12-04T11:00:00Z", emptyList(), false, "2026-12-04T11:00:00Z") }
}
