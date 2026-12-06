package agency.android.inbox

import agency.android.client.node.Failure
import agency.android.client.node.NodeFailure
import agency.android.client.reading.Missing
import agency.android.client.reading.MissingState
import agency.android.client.reading.Reading
import agency.android.client.reading.countOf
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Test

/** The inbox's answer is whole only when the node read every team: a team it could not read leaves it partial, named. */
class InboxReadingTest {
    @Test fun aSnapshotWithEveryTeamReadIsWhole() {
        val snapshot = fixtureInbox()
        assertEquals(Reading.Complete(snapshot), inboxReading(snapshot))
        assertSame(snapshot, inboxReading(snapshot).snapshotSoFar())
    }

    @Test fun aTeamTheNodeCouldNotReadLeavesItPartialAndNamesTheTeam() {
        val base = fixtureInbox()
        val team = base.teams.single().copy(source = base.teams.single().source.copy(error = "unreachable"))
        val snapshot = base.copy(teams = listOf(team))
        val reading = inboxReading(snapshot)
        assertEquals(Reading.Partial(snapshot, listOf(Missing(team, MissingState.Unreadable, "unreachable"))), reading)
        assertSame(snapshot, reading.snapshotSoFar())
        assertNull(reading.countOf { it.teams.size })
    }

    @Test fun aFailedReadIsUnreadableWithTheFailureKept() {
        val failure = NodeFailure(Failure.TRANSPORT)
        val reading = inboxFailure(failure)
        assertSame(failure, (reading as Reading.Unreadable).failures.single().cause)
        assertEquals("TRANSPORT", reading.failures.single().why)
        assertNull(reading.snapshotSoFar())
        assertNull(Reading.Loading.snapshotSoFar())
    }
}
