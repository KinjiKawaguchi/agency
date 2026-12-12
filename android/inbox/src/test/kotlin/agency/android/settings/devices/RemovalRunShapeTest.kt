package agency.android.settings.devices

import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * "A change is sent once: the run has no way to put the org it has just tried back in the queue" holds only if no code can build a run other than through `of` and the steps: the run has
 * no public constructor and no copy, so a stopped run cannot be restarted and a queue cannot be refilled.
 */
class RemovalRunShapeTest {
    @Test fun aRunIsMadeOnlyFromAPlanAndItsStepsNeverByHand() {
        val type = RemovalRun::class.java
        // The compiler adds a synthetic constructor with a marker parameter so that `of` can call the private one; Kotlin code cannot call it, so it is not a way to a run.
        val callable = type.constructors.filter { !it.isSynthetic }
        assertTrue("no public constructor: $callable", callable.isEmpty())
        assertTrue("no copy: a stopped run cannot be restarted or re-queued", type.methods.none { it.name == "copy" || it.name.startsWith("copy$") })
    }
}
