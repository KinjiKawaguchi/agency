package agency.android.app.talk.host

import agency.android.app.talk.drafts.*
import agency.android.app.AgencyApplication
import agency.android.app.talk.voice.answer
import android.Manifest
import androidx.activity.result.ActivityResultRegistry
import androidx.activity.result.ActivityResultRegistryOwner
import androidx.activity.result.contract.ActivityResultContract
import androidx.activity.compose.LocalActivityResultRegistryOwner
import androidx.core.app.ActivityOptionsCompat
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.text.TextRange
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.shadows.ShadowSpeechRecognizer
import agency.android.app.talk.outbox.*
import agency.android.app.talk.storage.*
import agency.android.client.talk.*
import agency.android.inbox.InboxTheme
import agency.android.talk.TalkWords
import agency.android.talk.composer.*
import agency.android.talk.conversation.*
import android.graphics.Bitmap
import android.graphics.Canvas
import android.view.inspector.WindowInspector
import androidx.compose.runtime.*
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import java.io.File
import java.time.Clock
import java.time.Instant
import java.time.ZoneOffset
import kotlinx.coroutines.*
import org.junit.*
import org.junit.Assert.*
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@OptIn(ExperimentalTestApi::class)
abstract class MessageHostScreenSupport {
    @get:Rule val compose = createComposeRule()
    @get:Rule val temporary = TemporaryFolder()
    protected val f = MessageStoreFixture()
    protected val key = ConversationKey("acme", "app", "worker-7")
    protected val jobs = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    protected var host: HostMessages? = null
    protected var voiceVisible = true
    protected var stopForNavigation: () -> Unit = {}
    protected var registry: ActivityResultRegistry? = null
    protected var broken = false
    protected var failDraft = false
    protected var posts = 0
    protected var signs = 0
    protected var beforeSign: () -> Unit = {}
    protected var reads = 0
    protected var authorized = true
    protected var signIn = false
    protected val store get() = FileMessageStore(File(temporary.root, "messages"), syncDirectory = {})
    protected val drafts get() = FileMessageDraftStore(File(temporary.root, "drafts"), syncDirectory = {})
    protected var conversation = Conversation("acme", "app", "App", "worker-7", "Research agent", false,
        emptyList(), readAt = "2026-12-04T00:00:01Z")

    @After fun close() { compose.runOnIdle { host?.close(); jobs.cancel() } }

    protected fun show(phase: MessagePhase?) {
        if (phase != null) store.write(store.read(f.scope), listOf(f.entry(phase = phase)))
        val storage = HostTalkStorage(object : MessageStore by store {
            override fun read(scope: agency.android.app.enrollment.KeyScope): MessageSnapshot {
                if (broken) throw MessageStoreUnavailable()
                return store.read(scope)
            }
        }, object : MessageDraftStore by drafts {
            override fun write(previous: DraftSnapshot, text: String): DraftSnapshot? {
                if (failDraft) throw DraftUnavailable()
                return drafts.write(previous, text)
            }
        }, FileTalkRetirements(File(temporary.root, "retired"), syncDirectory = {}))
        val port = object : MessageHostPort {
            override suspend fun refresh(): Map<String, MessageReadiness> {
                if (signIn) throw agency.android.client.node.NodeFailure(agency.android.client.node.Failure.NOT_ADMITTED)
                return mapOf("acme" to MessageReadiness.READY)
            }
            override suspend fun sign(submission: MessageSubmission): KeptMessage { beforeSign(); signs++; return f.entry(text = submission.text) }
            override suspend fun authorized(message: KeptMessage) = authorized
            override suspend fun send(message: KeptMessage): MessageSendResult { posts++; return MessageSendResult.Accepted }
        }
        compose.runOnIdle { host = HostMessages(f.scope, jobs, storage, port,
            Clock.fixed(Instant.parse("2026-12-04T00:00:01Z"), ZoneOffset.UTC), Dispatchers.Main.immediate, { true }, {}) }
        val model = requireNotNull(host)
        compose.setContent { InboxTheme {
            val registryOwner = registry?.let { one -> object : ActivityResultRegistryOwner {
                override val activityResultRegistry = one
            } } ?: requireNotNull(LocalActivityResultRegistryOwner.current)
            CompositionLocalProvider(LocalActivityResultRegistryOwner provides registryOwner) {
            val writing = hostMessageWriting(model, conversation, null, true,
                { reads++; model.refresh() }, {}, visible = { voiceVisible },
                onNavigation = { stop -> stopForNavigation = stop; { stopForNavigation = {} } })
            ConversationScreen(ConversationState(read = agency.android.client.reading.Reading.Complete(conversation)), {}, {}, {}, writing = writing)
            }
        } }
    }

    protected fun capture(name: String) {
        val directory = File(System.getProperty("agency.captures"), "sending-host").apply { mkdirs() }
        compose.runOnIdle {
            val view = WindowInspector.getGlobalWindowViews().last { it.isShown }
            val bitmap = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)
            view.draw(Canvas(bitmap))
            File(directory, "$name.png").outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
            bitmap.recycle()
        }
    }
}
