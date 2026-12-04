package agency.android.app.talk.host

import agency.android.app.admission.HomeNode
import agency.android.app.enrollment.*
import agency.android.app.signing.DecisionKeys
import agency.android.app.talk.signing.MessageAuthentication
import agency.android.app.talk.storage.HostTalkStorage
import java.time.Clock
import kotlinx.coroutines.*

internal class HostMessageFactory(private val deviceKeys: DeviceKeys, private val signingKeys: DecisionKeys,
    private val authentication: MessageAuthentication, private val clock: Clock = Clock.systemUTC(),
    private val io: CoroutineDispatcher = Dispatchers.IO,
) {
    fun open(node: HomeNode, scope: KeyScope, jobs: CoroutineScope, storage: HostTalkStorage,
        current: () -> Boolean, changed: () -> Unit, accountChanged: () -> Unit): HostMessages =
        HostMessages(scope, jobs, storage, NodeMessageHostPort(node, scope, deviceKeys, signingKeys,
            authentication, io, current, accountChanged), clock, io, current, changed)
}
