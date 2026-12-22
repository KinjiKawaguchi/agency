package agency.android.app.notices

import android.content.Context
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

/** What a sign-in keeps for the job, and that a disconnect takes all of it away: the files and the job. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class AndroidHostNoticesTest {
    private val context: Context = RuntimeEnvironment.getApplication()
    private val events = mutableListOf<String>()
    private val schedule = object : NoticeScheduling {
        override fun start(context: Context) { events += "start" }
        override fun stop(context: Context) { events += "stop" }
    }
    private val notices = AndroidHostNotices(context, schedule) { it.run() }
    private val home = File(noticeFolder(context), "home")
    private val told = File(noticeFolder(context), "told.json")

    @Test fun aSignInKeepsTheOriginAndOnlyTheOriginAndStartsTheJob() {
        notices.signedIn("https://node.example")
        assertEquals("https://node.example", home.readText())
        assertEquals(listOf("start"), events)
        assertEquals(listOf("home"), noticeFolder(context).list()!!.toList())
    }

    @Test fun aDisconnectRemovesBothFilesAndStopsTheJob() {
        notices.signedIn("https://node.example")
        toldFiles(context).write(Told("alice", setOf("acme/app/r-1"), emptySet(), emptyMap()))
        assertTrue(told.exists())
        notices.signedOut()
        assertFalse(home.exists())
        assertFalse(told.exists())
        assertEquals(listOf("start", "stop"), events)
    }

    @Test fun aSignInToAnotherHomeForgetsWhatWasToldOfTheFirst() {
        notices.signedIn("https://node.example")
        toldFiles(context).write(Told("alice", setOf("acme/app/r-1"), emptySet(), emptyMap()))
        notices.signedIn("https://other.example")
        assertFalse(told.exists())
        assertEquals("https://other.example", home.readText())
    }

    @Test fun aSignInToTheSameHomeKeepsWhatWasTold() {
        notices.signedIn("https://node.example")
        toldFiles(context).write(Told("alice", setOf("acme/app/r-1"), emptySet(), emptyMap()))
        notices.signedIn("https://node.example")
        assertTrue(told.exists())
    }
}
