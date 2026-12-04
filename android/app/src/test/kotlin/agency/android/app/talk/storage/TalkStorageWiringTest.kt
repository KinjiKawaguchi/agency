package agency.android.app.talk.storage

import agency.android.app.*
import agency.android.app.admission.Admission
import agency.android.app.desk.*
import agency.android.app.talk.drafts.*
import agency.android.app.talk.outbox.*
import agency.android.client.talk.ConversationKey
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import java.io.File
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import android.os.Looper
import android.system.Os
import java.io.FileDescriptor
import org.robolectric.annotation.Implementation
import org.robolectric.annotation.Implements
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = TalkStorageTestApplication::class, shadows = [DirectorySyncOs::class])
class TalkStorageWiringTest {
    @get:Rule val compose = createAndroidComposeRule<MainActivity>()

    @Test fun launcherOwnsBothStoresAndDisconnectDiscardsTheirPhysicalFiles() {
        val context = compose.activity.applicationContext
        val fixture = MessageStoreFixture()
        val messageDir = File(context.noBackupFilesDir, "message-outbox")
        val draftDir = File(context.noBackupFilesDir, "message-drafts")
        val messages = FileMessageStore(messageDir, syncDirectory = {})
        val drafts = FileMessageDraftStore(draftDir, syncDirectory = {})
        val draft = DraftScope(fixture.scope, ConversationKey("acme", "app", "worker-7"))
        requireNotNull(messages.write(messages.read(fixture.scope), listOf(fixture.entry())))
        requireNotNull(drafts.write(drafts.read(draft), "unfinished"))
        val model = (compose.activity.application as AgencyApplication).hostModel
        try {
            compose.runOnIdle { model.connect(fixture.scope.origin) }
            compose.waitUntil(5_000) { shadowOf(Looper.getMainLooper()).idle(); !model.state.value.busy }
            compose.onNodeWithText(compose.activity.getString(agency.android.app.R.string.change_node)).assertIsDisplayed()
            compose.runOnIdle { model.departure.request() }
            compose.waitUntil(5_000) { shadowOf(Looper.getMainLooper()).idle(); model.departure.state.value != DisconnectPrompt.Checking }
            val snapshot = (model.departure.state.value as DisconnectPrompt.Confirm).snapshot
            assertEquals(1, snapshot.messageCount)
            assertEquals(1, snapshot.draftIds?.size)
            compose.runOnIdle { model.departure.confirm() }
            compose.waitUntil(5_000) { shadowOf(Looper.getMainLooper()).idle(); model.state.value.address == null && !model.state.value.busy }
            assertFalse(messageDir.listFiles()!!.any { it.extension == "json" })
            assertFalse(draftDir.listFiles()!!.any { it.extension == "json" })
        } finally { compose.runOnIdle { model.disconnect() } }
    }
}

class TalkStorageTestApplication : AgencyApplication() {
    internal override val admission = Admission { FakeNode() }
}

/** Robolectric lacks directory descriptors. File writes and retirement use real files; fsync is not proved here. */
@Implements(Os::class)
class DirectorySyncOs {
    companion object {
        @JvmStatic @Implementation fun open(path: String, flags: Int, mode: Int): FileDescriptor {
            require(File(path).isDirectory)
            return FileDescriptor()
        }
        @JvmStatic @Implementation fun fsync(descriptor: FileDescriptor) = Unit
        @JvmStatic @Implementation fun close(descriptor: FileDescriptor) = Unit
    }
}
