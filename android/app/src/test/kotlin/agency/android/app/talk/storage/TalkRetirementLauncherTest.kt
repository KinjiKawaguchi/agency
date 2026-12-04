package agency.android.app.talk.storage

import agency.android.app.*
import agency.android.app.desk.HostModel
import agency.android.app.talk.drafts.*
import agency.android.app.talk.outbox.*
import agency.android.client.talk.ConversationKey
import android.os.Looper
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.lifecycle.ViewModelProvider
import java.io.File
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = TalkStorageTestApplication::class, shadows = [DirectorySyncOs::class])
class TalkRetirementLauncherTest {
    @get:Rule val compose = createAndroidComposeRule<MainActivity>()

    @Test fun launcherReplaysTheDurableIntentBeforeExposingItsNewSession() {
        val context = compose.activity.applicationContext
        val fixture = MessageStoreFixture()
        val messageDir = File(context.noBackupFilesDir, "message-outbox")
        val draftDir = File(context.noBackupFilesDir, "message-drafts")
        val messages = FileMessageStore(messageDir, syncDirectory = {})
        val drafts = FileMessageDraftStore(draftDir, syncDirectory = {})
        val draft = DraftScope(fixture.scope, ConversationKey("acme", "app", "worker-7"))
        requireNotNull(messages.write(messages.read(fixture.scope), listOf(fixture.entry())))
        requireNotNull(drafts.write(drafts.read(draft), "unfinished"))
        FileTalkRetirements(File(context.noBackupFilesDir, "talk-retirements"), syncDirectory = {})
            .begin(fixture.scope.origin)
        val model = ViewModelProvider(compose.activity)[HostModel::class.java]
        try {
            compose.runOnIdle { model.connect(fixture.scope.origin) }
            compose.waitUntil(5_000) { shadowOf(Looper.getMainLooper()).idle(); !model.state.value.busy }
            assertEquals(fixture.scope.origin, model.state.value.address)
            assertFalse(messageDir.listFiles()!!.any { it.extension == "json" })
            assertFalse(draftDir.listFiles()!!.any { it.extension == "json" })
            assertTrue(FileTalkRetirements(File(context.noBackupFilesDir, "talk-retirements"),
                syncDirectory = {}).pending().isEmpty())
        } finally { compose.runOnIdle { model.disconnect() } }
    }
}
