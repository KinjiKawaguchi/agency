package agency.android.client.inbox

import agency.android.client.fixture
import agency.android.client.fixtureClient
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** A node that keeps titles off notifications says so in `/api/me`, and leaves the word out, never `false`, when it does not. */
class MeHidesTitlesTest {
    @Test fun theNodesWordReachesTheViewer() {
        assertTrue(fixtureClient(me = fixture("me-hides-titles")).inbox().me.hidesTitles)
    }

    @Test fun anAbsentWordIsATitleTheNodeLetsOut() {
        assertFalse(fixtureClient(me = fixture("me-member")).inbox().me.hidesTitles)
    }

    @Test fun aWordThatIsNotTrueHidesNothing() {
        val wrong = fixture("me-hides-titles").replace(Regex("\"hidesTitles\"\\s*:\\s*true"), "\"hidesTitles\": \"true\"")
        assertFalse(fixtureClient(me = wrong).inbox().me.hidesTitles)
    }
}
