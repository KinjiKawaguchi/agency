package agency.android.app

import agency.android.app.admission.HomeNode
import agency.android.app.enrollment.*
import agency.android.client.inbox.*
import agency.android.client.pairing.*
import java.io.File
import kotlinx.serialization.json.Json

internal inline fun <reified T> fixture(name: String): T = Json { ignoreUnknownKeys = true }
    .decodeFromString(File(System.getProperty("agency.fixtures"), "client/$name.json").readText())

internal fun snapshot(): InboxSnapshot = InboxSnapshot(
    Me(Account("alice", "Alice"), listOf(Org("acme", "Acme", listOf(Team("app", "App")))), emptyList(), false),
    listOf(fixture<TeamSnapshot>("team-snapshot-local")),
)

internal fun identity(): PairingIdentity = fixture<DeviceList>("device-list-p256").requests.single().let {
    PairingIdentity(it.publicKey, it.deviceId, it.pairingCode)
}

internal class FakeKeys : DeviceKeys {
    var existing: PairingIdentity? = null
    var created: List<KeyScope> = emptyList()
    var reads = 0
    var fail = false
    override fun existing(scope: KeyScope): PairingIdentity? { reads++; return existing }
    override fun enroll(scope: KeyScope): PairingIdentity {
        if (fail) throw KeyUnavailable()
        created = created + scope
        return identity().also { existing = it }
    }
}

internal class FakeNode : HomeNode {
    var snapshot = snapshot()
    var devices = DeviceList(listOf(OrgDevices("acme", emptyList())), emptyList())
    var requests = 0
    var reads = 0
    var beforeRequest: (() -> Unit)? = null
    var onInbox: (() -> Unit)? = null
    var wrongRequest = false
    override fun inbox(): InboxSnapshot { reads++; onInbox?.invoke(); return snapshot }
    var now = java.time.Instant.parse("2026-12-02T00:00:00Z")
    var sent = emptyList<agency.android.client.node.SignedDecisionSubmission>()
    var send: () -> agency.android.client.node.DecisionReply = { agency.android.client.node.DecisionReply(202, null) }
    override fun decisionTime() = now
    override fun sendDecision(submission: agency.android.client.node.SignedDecisionSubmission): agency.android.client.node.DecisionReply {
        sent = sent + submission
        return send()
    }
    override fun devices() = devices
    override fun requestDevice(label: String, identity: PairingIdentity): DeviceRequest {
        beforeRequest?.invoke()
        requests++
        val request = DeviceRequest(identity.publicKey, identity.deviceId,
            if (wrongRequest) "wrong-code" else identity.pairingCode, label, "hardware")
        devices = devices.copy(requests = listOf(request))
        return request
    }
}
