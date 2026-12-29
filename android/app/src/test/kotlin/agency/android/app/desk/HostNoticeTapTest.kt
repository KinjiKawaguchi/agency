package agency.android.app.desk

import agency.android.app.FakeKeys
import agency.android.app.FakeNode
import agency.android.app.admission.Admission
import agency.android.app.admission.ConversationHomeNode
import agency.android.app.admission.HomeNode
import agency.android.app.signing.SigningFixture
import agency.android.app.lookOrNotYet
import agency.android.app.waitForText
import agency.android.app.enrollment.Enrollment
import agency.android.app.notices.NoticeTarget
import agency.android.app.decisions.*
import agency.android.app.signing.*
import agency.android.client.inbox.RootChange
import agency.android.client.talk.ConversationKey
import agency.android.client.talk.Conversations
import agency.android.inbox.InboxTheme
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.onAllNodesWithTag
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** A tap on a notice reaches the screen it names, through the host's own model and screen. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class HostNoticeTapTest {
    @get:Rule val compose = createComposeRule()

    private val fake = FakeNode()
    private val request = fake.snapshot.requests.first().key

    private fun connected(node: HomeNode = fake): HostModel {
        val model = HostModel(Admission { node }, Enrollment(FakeKeys()), Dispatchers.Main)
        compose.setContent { InboxTheme { HostScreen(model) } }
        compose.runOnIdle { model.connect("http://127.0.0.1:4700") }
        compose.waitForText("Make a key?")
        return model
    }

    /** A model with the screen that signs, as the app has it for an account that may sign: that screen keeps its own selection. */
    private fun signing(work: CoroutineDispatcher = Dispatchers.Main): HostModel {
        val keys = FakeKeys()
        val factory = HostDecisionFactory(MemoryDecisionStore(), keys, SigningFixture().keys, DecisionAuthentication { signature, _ -> signature }, { false }, {}, io = work)
        return HostModel(Admission { fake }, Enrollment(keys), Dispatchers.Main, factory, notices = agency.android.app.notices.FakeHostNotices("http://127.0.0.1:4700"))
    }

    private fun HostModel.openedToSign() = state.value.decisions?.session?.state?.selected

    @Test fun aTapOnARequestOpensItInTheScreenThatSigns() {
        val model = signing()
        compose.setContent { InboxTheme { HostScreen(model) } }
        try {
            compose.runOnIdle { model.connect("http://127.0.0.1:4700") }
            compose.waitForText("Make a key?")
            until { model.state.value.decisions != null }
            compose.runOnIdle { model.noticeTapped(NoticeTarget.Request(request.org, request.team, request.request)) }
            until { model.openedToSign() == request }
            compose.onNodeWithTag("answer-text").assertExists()
            // One step back closes it: nothing else is left open behind it.
            compose.runOnIdle { assertNull(model.state.value.selected) }
        } finally { compose.runOnIdle { model.disconnect() } }
    }

    @Test fun aRequestTappedBeforeTheScreenThatSignsIsThereOpensOnceItIs() {
        // The screen that signs is opened on a dispatcher that is held, so that it comes after the tap was answered.
        val work = kotlinx.coroutines.test.TestCoroutineScheduler()
        val model = signing(kotlinx.coroutines.test.StandardTestDispatcher(work))
        compose.setContent { InboxTheme { HostScreen(model) } }
        try {
            compose.runOnIdle { model.noticeTapped(NoticeTarget.Request(request.org, request.team, request.request)) }
            until { model.noticeTarget.value == null && model.state.value.selected != null }
            compose.runOnIdle { assertNull(model.state.value.decisions) }
            compose.waitUntil(5_000) { lookOrNotYet { work.advanceUntilIdle(); model.openedToSign() == request } }
            compose.onNodeWithTag("answer-text").assertExists()
            compose.runOnIdle { assertNull(model.state.value.selected) }
        } finally { compose.runOnIdle { model.disconnect() } }
    }

    /** Waits for a condition of the model, with a look at the screen in each try: the look is what lets the model's own work run in this harness. */
    private fun until(condition: () -> Boolean) =
        compose.waitUntil(5_000) { lookOrNotYet { compose.onAllNodes(isRoot()).fetchSemanticsNodes(); condition() } }

    @Test fun aTapOnARequestOpensThatRequest() {
        val model = connected()
        compose.runOnIdle { model.noticeTapped(NoticeTarget.Request(request.org, request.team, request.request)) }
        until { model.state.value.selected != null }
        compose.runOnIdle {
            assertEquals("request:${request.org}:${request.team}:${request.request}", model.state.value.selected)
            assertNull(model.noticeTarget.value)
        }
    }

    @Test fun aTapOnARequestThatIsGoneOpensNothingAndSaysWhyUntilAnotherIsOpened() {
        val why = "This request is not in the inbox. It was decided, or it no longer waits for your answer."
        val model = connected()
        compose.runOnIdle { model.noticeTapped(NoticeTarget.Request(request.org, request.team, "gone")) }
        until { model.noticeTarget.value == null }
        compose.waitForText(why)
        compose.runOnIdle { assertNull(model.state.value.selected) }
        compose.onNodeWithText("Make a key?").performClick()
        until { model.state.value.selected != null }
        compose.onNodeWithText(why).assertDoesNotExist()
    }

    @Test fun aTapOnTheDevicesOpensTheDevicesRowOfTheSettings() {
        val model = connected()
        compose.runOnIdle { model.noticeTapped(NoticeTarget.Devices) }
        compose.waitUntil(5_000) { lookOrNotYet { compose.onAllNodesWithTag("settings-back").fetchSemanticsNodes().isNotEmpty() } }
        compose.onNodeWithTag("settings-back").assertExists()
        compose.runOnIdle { assertNull(model.noticeTarget.value) }
    }

    private fun holdAChange() {
        fake.snapshot = fake.snapshot.copy(me = fake.snapshot.me.copy(rootChanges = listOf(
            RootChange("h-0123", "acme", "future", "Root change", "2026-12-01T00:00:00Z"))))
    }

    private fun showsOnlyTheHeldChange() {
        compose.waitForText("Root change")
        compose.onNodeWithText("Make a key?").assertDoesNotExist()
    }

    @Test fun aTapOnAHeldChangeReadsAgainAndListsTheHeldChangesAlone() {
        val model = connected()
        holdAChange()
        compose.runOnIdle { model.noticeTapped(NoticeTarget.HeldChanges) }
        showsOnlyTheHeldChange()
        compose.runOnIdle { assertNull(model.noticeTarget.value) }
    }

    @Test fun aTapOnAHeldChangeListsThemInTheInboxThatDecidesAndClosesTheOpenRequest() {
        val keys = FakeKeys()
        val factory = HostDecisionFactory(MemoryDecisionStore(), keys, SigningFixture().keys, DecisionAuthentication { signature, _ -> signature }, { false }, {}, io = Dispatchers.Main)
        val model = HostModel(Admission { fake }, Enrollment(keys), Dispatchers.Main, factory)
        compose.setContent { InboxTheme { HostScreen(model) } }
        try {
            compose.runOnIdle { model.connect("http://127.0.0.1:4700") }
            compose.waitForText("Make a key?")
            until { model.state.value.decisions != null }
            compose.onNodeWithText("Make a key?").performClick()
            until { model.state.value.decisions?.session?.state?.selected != null }
            holdAChange()
            compose.runOnIdle { model.noticeTapped(NoticeTarget.HeldChanges) }
            showsOnlyTheHeldChange()
            compose.runOnIdle {
                assertNull(model.state.value.decisions?.session?.state?.selected)
                assertNull(model.state.value.askedConditions)
            }
            // It was asked once: the conditions are the person's to change afterwards.
            compose.onNodeWithTag("kind:ALL").performClick()
            compose.waitForText("Make a key?")
        } finally { compose.runOnIdle { model.disconnect() } }
    }

    @Test fun aTapWithNoHomeConnectedKeepsTheHeldChangesAloneOnceTheScreenThatSignsIsThere() {
        holdAChange()
        val keys = FakeKeys()
        // The screen that signs is opened on a dispatcher that is held, so that it comes after the tap was answered.
        val signingWork = kotlinx.coroutines.test.TestCoroutineScheduler()
        val factory = HostDecisionFactory(MemoryDecisionStore(), keys, SigningFixture().keys, DecisionAuthentication { signature, _ -> signature }, { false }, {},
            io = kotlinx.coroutines.test.StandardTestDispatcher(signingWork))
        val model = HostModel(Admission { fake }, Enrollment(keys), Dispatchers.Main, factory, notices = agency.android.app.notices.FakeHostNotices("http://127.0.0.1:4700"))
        compose.setContent { InboxTheme { HostScreen(model) } }
        try {
            compose.runOnIdle { model.noticeTapped(NoticeTarget.HeldChanges) }
            showsOnlyTheHeldChange()
            compose.runOnIdle { assertNull(model.state.value.decisions) }
            compose.waitUntil(5_000) { lookOrNotYet { signingWork.advanceUntilIdle(); model.state.value.decisions != null } }
            showsOnlyTheHeldChange()
        } finally { compose.runOnIdle { model.disconnect() } }
    }

    @Test fun aTapOnANoticeOfATeamsNodeOpensTheInbox() {
        val model = connected()
        fun settingsOpen() = compose.onAllNodesWithTag("settings-back").fetchSemanticsNodes().isNotEmpty()
        compose.runOnIdle { model.noticeTapped(NoticeTarget.Devices) }
        compose.waitUntil(5_000) { lookOrNotYet { settingsOpen() } }
        compose.runOnIdle { model.noticeTapped(NoticeTarget.Inbox) }
        compose.waitUntil(5_000) { lookOrNotYet { !settingsOpen() } }
        compose.runOnIdle { assertNull(model.noticeTarget.value) }
    }

    @Test fun aTapOnAConversationOpensItInTheTalk() {
        TalkTestNode().use { server ->
            val node = object : HomeNode by fake, ConversationHomeNode {
                override fun conversations(): Conversations = server.client()
            }
            val model = connected(node)
            compose.runOnIdle { model.noticeTapped(NoticeTarget.Conversation("acme", "app", "writer")) }
            until { model.talk.state.value.selected == ConversationKey("acme", "app", "writer") }
            compose.runOnIdle {
                assertTrue(model.talk.state.value.visible)
                assertNull(model.noticeTarget.value)
            }
        }
    }

    @Test fun aTapWhileTheHomeIsBeingConnectedOpensOnceItIsRead() {
        val model = HostModel(Admission { fake }, Enrollment(FakeKeys()), Dispatchers.Main)
        compose.setContent { InboxTheme { HostScreen(model) } }
        compose.runOnIdle {
            model.connect("http://127.0.0.1:4700")
            model.noticeTapped(NoticeTarget.Request(request.org, request.team, request.request))
        }
        until { model.state.value.selected != null }
        compose.runOnIdle { assertEquals("request:${request.org}:${request.team}:${request.request}", model.state.value.selected) }
    }

    @Test fun aTapWhileTheHostReadsAgainWaitsForTheReadAndThenOpens() {
        // The model's reads run on a dispatcher that is held, so that a read does not end until the test lets it.
        val reads = kotlinx.coroutines.test.TestCoroutineScheduler()
        val model = HostModel(Admission { fake }, Enrollment(FakeKeys()), kotlinx.coroutines.test.StandardTestDispatcher(reads))
        compose.setContent { InboxTheme { HostScreen(model) } }
        compose.runOnIdle { model.connect("http://127.0.0.1:4700"); reads.advanceUntilIdle() }
        compose.waitForText("Make a key?")
        compose.runOnIdle { model.refresh(); model.noticeTapped(NoticeTarget.Request(request.org, request.team, request.request)) }
        // The read is held: the screen has had its looks and the tap is still waiting, not answered with nothing.
        repeat(5) { compose.onAllNodes(isRoot()).fetchSemanticsNodes() }
        compose.runOnIdle { assertEquals(NoticeTarget.Request(request.org, request.team, request.request), model.noticeTarget.value) }
        compose.runOnIdle { reads.advanceUntilIdle() }
        until { model.state.value.selected != null }
        compose.runOnIdle { assertEquals("request:${request.org}:${request.team}:${request.request}", model.state.value.selected) }
    }

    @Test fun aTapWithNoHomeConnectedConnectsToTheKeptHomeAndOpensTheRequest() {
        val notices = agency.android.app.notices.FakeHostNotices("http://127.0.0.1:4700")
        val model = HostModel(Admission { fake }, Enrollment(FakeKeys()), Dispatchers.Main, notices = notices)
        compose.setContent { InboxTheme { HostScreen(model) } }
        compose.runOnIdle { model.noticeTapped(NoticeTarget.Request(request.org, request.team, request.request)) }
        until { model.state.value.selected != null }
        compose.runOnIdle { assertEquals("request:${request.org}:${request.team}:${request.request}", model.state.value.selected) }
    }
}
