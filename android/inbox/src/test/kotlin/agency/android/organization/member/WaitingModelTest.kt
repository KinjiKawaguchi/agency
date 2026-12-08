package agency.android.organization.member

import agency.android.client.node.Failure
import agency.android.client.organization.state.UnitRead
import org.junit.Assert.assertEquals
import org.junit.Test

/** What the viewer's page can say of the requests that wait for them: by team, and never a total over a team that was not read. */
class WaitingModelTest {
    private val teams = listOf("product", "app", "site")

    @Test fun nothingIsSaidUntilEveryTeamHasAnswered() {
        assertEquals(WaitingReading.Awaiting, waitingOf(teams, emptyMap()))
        assertEquals(WaitingReading.Awaiting, waitingOf(teams, mapOf("product" to UnitRead.Ready(1), "app" to UnitRead.Ready(1))))
    }

    @Test fun theTeamsThatHaveSomeAreListedInTheOrderOfTheChartAndTheOnesWithNoneAreLeftOut() {
        val answers = mapOf("site" to UnitRead.Ready(4), "app" to UnitRead.Ready(0), "product" to UnitRead.Ready(2))
        assertEquals(WaitingReading.Known(listOf(WaitingIn("product", 2), WaitingIn("site", 4)), emptyList()), waitingOf(teams, answers))
    }

    @Test fun aTeamThatCouldNotBeReadIsNamedWhateverTheReasonAndIsNotCountedAsHavingNone() {
        for (unread in listOf(UnitRead.Failed(Failure.TRANSPORT), UnitRead.Denied, UnitRead.Unavailable)) {
            val answers = mapOf("product" to UnitRead.Ready(1), "app" to unread, "site" to UnitRead.Ready(0))
            assertEquals(unread.toString(), WaitingReading.Known(listOf(WaitingIn("product", 1)), listOf("app")), waitingOf(teams, answers))
        }
    }

    @Test fun anOrgWithoutTeamsHasNothingWaiting() {
        assertEquals(WaitingReading.Known(emptyList(), emptyList()), waitingOf(emptyList(), emptyMap()))
    }

    @Test fun aTeamOutsideTheListIsNotCounted() {
        assertEquals(WaitingReading.Known(emptyList(), emptyList()), waitingOf(listOf("app"), mapOf("app" to UnitRead.Ready(0), "other" to UnitRead.Ready(5))))
    }
}
