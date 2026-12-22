package agency.android.app.notices

import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/** A kind is on until it is turned off; the file belongs to the device, and what it cannot say is on. */
class NoticeKindsTest {
    @get:Rule val folder = TemporaryFolder()
    private val file get() = File(folder.root, "kinds")
    private val kinds get() = NoticeKindsFile(file)
    private val every = NoticeKind.entries.toSet()

    @Test fun everyKindIsOnUntilItIsTurnedOff() {
        assertEquals(every, kinds.on())
    }

    @Test fun aKindTurnedOffStaysOffAndTheOthersStayOn() {
        kinds.set(NoticeKind.REPLY, false)
        assertEquals(every - NoticeKind.REPLY, kinds.on())
        kinds.set(NoticeKind.DEVICE, false)
        assertEquals(every - NoticeKind.REPLY - NoticeKind.DEVICE, kinds.on())
    }

    @Test fun aKindTurnedOnAgainIsOnAndTheOthersStayOff() {
        kinds.set(NoticeKind.REPLY, false)
        kinds.set(NoticeKind.DEVICE, false)
        kinds.set(NoticeKind.REPLY, true)
        assertEquals(every - NoticeKind.DEVICE, kinds.on())
    }

    @Test fun aNameThatIsNotAKindTurnsNothingOff() {
        file.writeText("reply\nelsewhere\n")
        assertEquals(every - NoticeKind.REPLY, kinds.on())
    }

    @Test fun aFileThatIsTooLargeToBeOursTurnsNothingOff() {
        file.writeText("reply\n".repeat(400))
        assertEquals(every, kinds.on())
    }

    @Test fun eachNoticeHasTheKindThatTurnsItOff() {
        assertEquals(NoticeKind.REPLY, Notice.Reply("t", null, NoticeTarget.Conversation("acme", "app", "coder")).kind)
        assertEquals(NoticeKind.REQUEST, Notice.Request("t", null, null, NoticeTarget.Request("acme", "app", "r-1")).kind)
        assertEquals(NoticeKind.DEVICE, Notice.Device("t", null).kind)
        assertEquals(NoticeKind.HELD_CHANGE, Notice.HeldChange("t", null).kind)
        assertEquals(NoticeKind.TEAM_NODE, Notice.TeamNode("t", "App", 1, false).kind)
    }
}
