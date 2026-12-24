package agency.android.inbox.item.explanation

import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** A name sink that no control reached is said as that, apart from a row that lost its control (agency#5365). */
class NameSinkTest {
    @Test fun whenNoControlHadALookupItSaysTheSinkWasNotReachable() {
        val said = unreachedNameSink(listOf(0, 0, 0))
        assertTrue(said, said.orEmpty().startsWith("the name sink was not reachable at all: none of the 3 controls"))
    }

    @Test fun oneControlWithALookupShowsTheSinkIsThere() {
        assertNull(unreachedNameSink(listOf(0, 1, 0)))
    }

    @Test fun withNoControlOfANameThereIsNothingToSay() {
        assertNull(unreachedNameSink(emptyList()))
    }
}
