package agency.android.client.organization.state

import java.time.Clock
import java.time.Instant
import java.time.ZoneId

/** A clock a test moves by hand; it starts at the same instant, and stays there until it is moved. */
internal class SteppingClock(private var now: Long = 1_800_000_000_000L) : Clock() {
    fun advance(millis: Long) { now += millis }
    /** Moves on past the time a read of a team's view is kept, so that the next read is a new one. */
    fun pastSharedView() = advance(SHARED_VIEW_MILLIS)
    override fun millis(): Long = now
    override fun instant(): Instant = Instant.ofEpochMilli(now)
    override fun getZone(): ZoneId = ZoneId.of("UTC")
    override fun withZone(zone: ZoneId?): Clock = this
}
