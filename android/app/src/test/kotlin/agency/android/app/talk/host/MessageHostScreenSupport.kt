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
    internal val f = MessageStoreFixture()
    internal val key = ConversationKey("acme", "app", "worker-7")
    internal val jobs = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    internal var host: HostMessages? = null
    internal var voiceVisible = true
    internal var stopForNavigation: () -> Unit = {}
    internal var registry: ActivityResultRegistry? = null
    internal var broken = false
    internal var failDraft = false
    internal var posts = 0
    internal var signs = 0
    internal var beforeSign: () -> Unit = {}
    internal var reads = 0
    internal var authorized = true
    internal var signIn = false
    internal val store get() = FileMessageStore(File(temporary.root, "messages"), syncDirectory = {})
    internal val drafts get() = FileMessageDraftStore(File(temporary.root, "drafts"), syncDirectory = {})
    internal var conversation = Conversation("acme", "app", "App", "worker-7", "Research agent", false,
        emptyList(), readAt = "2026-12-04T00:00:01Z")
    /** What the node answered to the last read of the conversation: a test changes it to say a later read came. */
    internal var heard by mutableStateOf(conversation)
    /** What the node answers to a send, and a gate that holds the answer until a test completes it. */
    internal var sendResult: MessageSendResult = MessageSendResult.Accepted
    internal var sendGate: CompletableDeferred<Unit>? = null

    @After fun close() { compose.runOnIdle { host?.close(); jobs.cancel() } }

    internal fun show(phase: MessagePhase?) {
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
            override suspend fun send(message: KeptMessage): MessageSendResult { posts++; sendGate?.await(); return sendResult }
        }
        compose.runOnIdle { host = HostMessages(f.scope, jobs, storage, port,
            Clock.fixed(Instant.parse("2026-12-04T00:00:01Z"), ZoneOffset.UTC), Dispatchers.Main.immediate, { true }, {}) }
        val model = requireNotNull(host)
        heard = conversation
        compose.setContent { InboxTheme {
            val registryOwner = registry?.let { one -> object : ActivityResultRegistryOwner {
                override val activityResultRegistry = one
            } } ?: requireNotNull(LocalActivityResultRegistryOwner.current)
            CompositionLocalProvider(LocalActivityResultRegistryOwner provides registryOwner) {
            val writing = hostMessageWriting(model, conversation, null, true,
                { reads++; model.refresh() }, {}, visible = { voiceVisible },
                onNavigation = { stop -> stopForNavigation = stop; { stopForNavigation = {} } })
            ConversationScreen(ConversationState(read = agency.android.client.reading.Reading.Complete(heard)), {}, {}, {}, writing = writing)
            }
        } }
    }

    internal fun capture(name: String) {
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
