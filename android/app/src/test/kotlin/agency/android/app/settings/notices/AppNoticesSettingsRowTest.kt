package agency.android.app.settings.notices

import agency.android.app.desk.HostState
import agency.android.app.lookOrNotYet
import agency.android.app.notices.AlwaysOnService
import agency.android.app.notices.alwaysOnFile
import agency.android.app.notices.NoticeKind
import agency.android.app.notices.noticeKindsFile
import agency.android.app.settings.HostSettings
import agency.android.app.settings.SettingsReads
import agency.android.app.settings.settingsSections
import agency.android.app.snapshot
import agency.android.client.pairing.DeviceList
import agency.android.client.reading.Reading
import agency.android.inbox.InboxTheme
import agency.android.settings.SettingsGroup
import agency.android.settings.SettingsRow
import agency.android.settings.SettingsWords
import android.app.Application
import android.app.NotificationManager
import android.provider.Settings
import androidx.compose.foundation.layout.Column
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.LifecycleRegistry
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.test.core.app.ApplicationProvider
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

/** The row of this app's own notices: its count, its switches, what it says when Android keeps the app from notifying, and that a choice is kept. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class AppNoticesSettingsRowTest {
    @get:Rule val compose = createComposeRule()
    private val words = SettingsWords.forLanguage("en")
    private val context: Application get() = ApplicationProvider.getApplicationContext()
    private val member = HostState(devices = { DeviceList(emptyList(), emptyList()) })
    private val every = NoticeKind.entries.toSet()
    private val set = mutableListOf<Pair<NoticeKind, Boolean>>()
    private var opened = 0
    private val always = mutableListOf<Boolean>()

    private fun row(on: Set<NoticeKind>, isAllowed: Boolean = true, enabled: Boolean = true, isAlwaysOn: Boolean = false, offered: Set<NoticeKind> = every) =
        appNoticesSettingsRow(words, on, offered, isAllowed, enabled, AlwaysChoice(isAlwaysOn) { always += it }, { kind, isOn -> set += kind to isOn }) { opened++ }

    private fun show(row: SettingsRow) = compose.setContent { Column { row.detail(this) } }

    @Test fun theValueIsHowManyKindsAreOn() {
        assertEquals("Notifications of this app", row(every).title)
        assertEquals(Reading.Complete(words.text("values.count", "count" to 5)), row(every).value)
        val withoutTeamNode = row(every, offered = every - NoticeKind.TEAM_NODE)
        assertEquals("a kind the node does not offer is not counted", Reading.Complete(words.text("values.count", "count" to 4)), withoutTeamNode.value)
        assertEquals(Reading.Complete(words.text("values.count", "count" to 1)), row(setOf(NoticeKind.REPLY)).value)
    }

    @Test fun eachSwitchShowsItsKindAndAsksForTheOtherState() {
        show(row(every - NoticeKind.REPLY))
        compose.onNodeWithTag("app-notices-request").assertIsOn().assertTextContains("When a request is waiting for you").performClick()
        compose.onNodeWithTag("app-notices-reply").assertIsOff().assertTextContains("When an AI agent replies").performClick()
        compose.onNodeWithTag("app-notices-device").assertIsOn().assertTextContains("When a browser or app is waiting to be added").performClick()
        compose.onNodeWithTag("app-notices-root").assertIsOn().assertTextContains("When a signature is asked for").performClick()
        compose.onNodeWithTag("app-notices-teamNode").assertIsOn()
            .assertTextContains("When a team’s node does not answer for 24 hours, and when it answers again").performClick()
        assertEquals(
            listOf(NoticeKind.REQUEST to false, NoticeKind.REPLY to true, NoticeKind.DEVICE to false, NoticeKind.HELD_CHANGE to false, NoticeKind.TEAM_NODE to false), set,
        )
        compose.onNodeWithTag("app-notices-off").assertDoesNotExist()
        compose.onNodeWithTag("app-notices-open").assertDoesNotExist()
    }

    @Test fun theSwitchOfATeamsNodeIsThereOnlyTowardANodeThatSaysThem() {
        fun reading(teamNodes: List<agency.android.client.notices.TeamNodeNotice>?) =
            member.copy(read = Reading.Complete(snapshot().let { it.copy(me = it.me.copy(teamNodes = teamNodes)) }))
        var state by mutableStateOf(reading(null))
        compose.setContent { Column { hostAppNoticesRow(state, true, words)?.detail?.invoke(this) } }
        compose.onNodeWithTag("app-notices-request").assertExists()
        compose.onNodeWithTag("app-notices-teamNode").assertDoesNotExist()
        compose.runOnIdle { state = reading(emptyList()) }
        compose.onNodeWithTag("app-notices-teamNode").assertIsOn()
        compose.runOnIdle { state = member }
        compose.onNodeWithTag("app-notices-teamNode").assertDoesNotExist()
    }

    @Test fun whenAndroidKeepsTheAppFromNotifyingItSaysSoAndLeadsToTheSystemsSettings() {
        show(row(every, isAllowed = false))
        compose.onNodeWithTag("app-notices-off").assertTextContains("Notifications are off in Android settings", substring = true)
        compose.onNodeWithTag("app-notices-open").performClick()
        assertEquals(1, opened)
    }

    @Test fun nothingCanBeChangedWhileTheScreenIsNotEnabled() {
        show(row(every, isAllowed = false, enabled = false))
        compose.onNodeWithTag("app-notices-request").assertIsNotEnabled()
        compose.onNodeWithTag("app-notices-always").assertIsNotEnabled()
        compose.onNodeWithTag("app-notices-open").assertIsNotEnabled()
    }

    @Test fun theAlwaysConnectedSwitchSaysWhatItDoesAndAsksForTheOtherState() {
        show(row(every, isAlwaysOn = true))
        compose.onNodeWithTag("app-notices-always").assertIsOn().assertTextContains("Always connected").performClick()
        compose.onNodeWithText("about every 30 seconds", substring = true).assertExists()
        assertEquals(listOf(false), always)
        assertTrue(set.isEmpty())
    }

    @Test fun theModeIsOffUntilSwitchedOnAndTheSwitchStartsAndStopsItsService() {
        compose.setContent { Column { hostAppNoticesRow(member, true, words)?.detail?.invoke(this) } }
        compose.onNodeWithTag("app-notices-always").assertIsOff()
        assertNull(shadowOf(context).nextStartedService)
        compose.onNodeWithTag("app-notices-always").performClick()
        compose.onNodeWithTag("app-notices-always").assertIsOn()
        assertTrue(alwaysOnFile(context).isOn())
        assertEquals(AlwaysOnService::class.java.name, shadowOf(context).nextStartedService?.component?.className)
        compose.onNodeWithTag("app-notices-always").performClick()
        compose.onNodeWithTag("app-notices-always").assertIsOff()
        assertFalse(alwaysOnFile(context).isOn())
        assertEquals(AlwaysOnService::class.java.name, shadowOf(context).nextStoppedService?.component?.className)
    }

    @Test fun aModeKeptOnShowsOnTheNextScreen() {
        alwaysOnFile(context).set(true)
        compose.setContent { Column { hostAppNoticesRow(member, true, words)?.detail?.invoke(this) } }
        compose.onNodeWithTag("app-notices-always").assertIsOn()
    }

    @Test fun aChoiceIsKeptOnTheDeviceAndTheRowSaysTheNewCount() {
        var row: SettingsRow? = null
        compose.setContent {
            row = hostAppNoticesRow(member, true, words)
            Column { row?.detail?.invoke(this) }
        }
        compose.onNodeWithTag("app-notices-reply").performClick()
        compose.onNodeWithTag("app-notices-reply").assertIsOff()
        assertEquals(every - NoticeKind.REPLY, noticeKindsFile(context).on())
        assertEquals(Reading.Complete(words.text("values.count", "count" to 3)), row?.value)
    }

    @Test fun whatWasKeptIsWhatTheNextScreenShows() {
        noticeKindsFile(context).set(NoticeKind.DEVICE, false)
        compose.setContent { Column { hostAppNoticesRow(member, true, words)?.detail?.invoke(this) } }
        compose.onNodeWithTag("app-notices-device").assertIsOff()
        compose.onNodeWithTag("app-notices-request").assertIsOn()
    }

    @Test fun theSystemsSettingIsReadAndItsPageIsTheAppsOwn() {
        shadowOf(context.getSystemService(NotificationManager::class.java)).setNotificationsEnabled(false)
        compose.setContent { Column { hostAppNoticesRow(member, true, words)?.detail?.invoke(this) } }
        compose.onNodeWithTag("app-notices-open").performClick()
        val intent = shadowOf(context).nextStartedActivity
        assertEquals(Settings.ACTION_APP_NOTIFICATION_SETTINGS, intent.action)
        assertEquals(context.packageName, intent.getStringExtra(Settings.EXTRA_APP_PACKAGE))
    }

    @Test fun aChangeMadeInTheSystemsSettingsShowsWhenTheAppComesBack() {
        val owner = object : LifecycleOwner {
            val registry = LifecycleRegistry.createUnsafe(this)
            override val lifecycle: Lifecycle get() = registry
        }
        owner.registry.currentState = Lifecycle.State.RESUMED
        val system = shadowOf(context.getSystemService(NotificationManager::class.java))
        compose.setContent {
            CompositionLocalProvider(LocalLifecycleOwner provides owner) { Column { hostAppNoticesRow(member, true, words)?.detail?.invoke(this) } }
        }
        compose.onNodeWithTag("app-notices-off").assertDoesNotExist()
        compose.runOnIdle { owner.registry.currentState = Lifecycle.State.STARTED; system.setNotificationsEnabled(false); owner.registry.currentState = Lifecycle.State.RESUMED }
        compose.onNodeWithTag("app-notices-off").assertExists()
    }

    @Test fun theSettingsScreenHasTheRowForAMember() {
        compose.setContent { InboxTheme { HostSettings(true, member, {}, {}, openRow = APP_NOTICES_ROW) } }
        compose.waitUntil(5_000) { lookOrNotYet { compose.onAllNodesWithTag("app-notices-reply").fetchSemanticsNodes().isNotEmpty() } }
    }

    @Test fun aGuestHasNoSuchRowAndAMemberHasItFirstAmongTheNotices() {
        var guest: SettingsRow? = row(every)
        var mine: SettingsRow? = null
        compose.setContent {
            guest = hostAppNoticesRow(HostState(), true, words)
            mine = hostAppNoticesRow(member, true, words)
        }
        compose.waitForIdle()
        assertNull(guest)
        val voice = SettingsRow("voice", "Voice", null, null) {}
        val sections = settingsSections(member, words, voice, SettingsReads(), appNotices = mine)
        assertEquals(listOf("appNotices"), sections.single { it.group == SettingsGroup.NOTICES }.rows.map { it.id })
    }
}
