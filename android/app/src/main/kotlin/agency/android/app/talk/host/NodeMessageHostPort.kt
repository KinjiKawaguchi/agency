package agency.android.app.talk.host

import agency.android.app.admission.*
import agency.android.app.enrollment.*
import agency.android.app.signing.*
import agency.android.app.talk.outbox.KeptMessage
import agency.android.app.talk.signing.*
import agency.android.client.inbox.InboxSnapshot
import agency.android.client.pairing.*
import agency.android.client.talk.*
import agency.android.talk.composer.*
import java.util.UUID
import kotlinx.coroutines.*

/** Refresh identity and the exact org pairing before signing or sending a restored document. */
internal class NodeMessageHostPort(private val node: HomeNode, private val scope: KeyScope,
    private val deviceKeys: DeviceKeys, private val signingKeys: DecisionKeys,
    private val authentication: MessageAuthentication, private val io: CoroutineDispatcher,
    private val current: () -> Boolean, private val accountChanged: () -> Unit,
) : MessageHostPort {
    private val session = UUID.randomUUID().toString()
    private var signing: SigningContext? = null

    override suspend fun refresh(): Map<String, MessageReadiness> {
        val snapshot = snapshot()
        return withContext(io) {
            val identity = deviceKeys.existing(scope)
            val devices = if (identity == null) null else node.devices()
            snapshot.me.orgs.associate { org -> org.id to when {
                identity == null -> MessageReadiness.NOT_ADDED
                pairingStatus(requireNotNull(devices), org.id, identity) is PairingStatus.Ready -> MessageReadiness.READY
                else -> MessageReadiness.NOT_ADDED
            } }
        }.also { requireCurrent() }
    }

    override suspend fun sign(submission: MessageSubmission): KeptMessage {
        require(submission.scope.home == scope.origin && submission.scope.account == scope.account)
        val key = submission.scope.conversation
        requireScope(snapshot(), scope, key.org)
        val context = context(key.org) ?: throw MessageSigningUnavailable()
        withContext(io) { require(client().conversation(key).key == key) }
        val at = withContext(io) { node.decisionTime() }
        requireCurrent()
        signing = context
        try {
            val signer = MessageSigner(signingKeys, authentication) { signing.takeIf { current() } }
            val document = signer.sign(MessageToSign(context, submission, UUID.randomUUID().toString().replace("-", ""), at.toString()))
            requireCurrent()
            return KeptMessage(context.publicKey, document, submission.label)
        } finally { signing = null }
    }

    override suspend fun authorized(message: KeptMessage): Boolean {
        val content = message.content()
        requireScope(snapshot(), scope, content.key.org)
        val context = context(content.key.org) ?: return false
        requireCurrent()
        return context.deviceId == content.signer && context.publicKey == message.publicKey
    }

    override suspend fun send(message: KeptMessage): MessageSendResult {
        requireCurrent()
        return withContext(io) { client().send(SignedMessageSubmission(message.document)) }.also { requireCurrent() }
    }

    private suspend fun snapshot(): InboxSnapshot {
        requireCurrent()
        val snapshot = withContext(io) { node.inbox() }
        requireCurrent()
        if (snapshot.me.account.id != scope.account || snapshot.me.isGuest) {
            accountChanged()
            throw AccountChanged()
        }
        withContext(io) { client() }
        return snapshot
    }

    private suspend fun context(org: String): SigningContext? = withContext(io) {
        val identity = deviceKeys.existing(scope) ?: return@withContext null
        val pairing = pairingStatus(node.devices(), org, identity) as? PairingStatus.Ready ?: return@withContext null
        SigningContext(scope, session, org, pairing.deviceId, identity.publicKey)
    }.also { requireCurrent() }

    private fun client(): Conversations {
        val client = (node as ConversationHomeNode).conversations()
        require(client.account == scope.account && !client.isGuest && client.available)
        return client
    }

    private fun requireCurrent() { if (!current()) throw CancellationException() }
}
