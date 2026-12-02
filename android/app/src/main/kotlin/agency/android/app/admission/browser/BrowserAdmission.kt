package agency.android.app.admission.browser

import agency.android.app.admission.*
import agency.android.app.admission.credentials.*
import agency.android.app.enrollment.AccountChanged
import agency.android.client.node.NodeAddress
import android.content.Intent
import kotlinx.coroutines.*
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/** Browser work is cancellable; callbacks after process death have no matching in-memory attempt. */
internal class BrowserAdmission(
    private val policy: AppLinkPolicy,
    private val lifecycle: CredentialLifecycle,
    private val exchange: () -> BrowserExchange,
    private val launch: suspend (String) -> Unit,
    private val node: (NodeAddress, String) -> HomeNode,
    private val main: CoroutineDispatcher = Dispatchers.Main,
    private val io: CoroutineDispatcher = Dispatchers.IO,
) : Admission {
    private class Pending(val address: NodeAddress, val exchange: BrowserExchange,
        val callback: CompletableDeferred<String> = CompletableDeferred())
    private val gate = Mutex()
    private val callbackLock = Any()
    private var pending: Pending? = null
    private var connection: AdmittedHomeNode? = null

    override suspend fun open(address: NodeAddress): HomeNode = gate.withLock {
        if (!policy.allows(address)) throw AdmissionUnavailable()
        val active = connection?.takeIf { it.lease.address.origin == address.origin && lifecycle.isCurrent(it.lease) }
            ?: newConnection(address).also { connection = it }
        try {
            if (active.needsSignIn()) signIn(active)
            active
        } catch (cancelled: CancellationException) {
            withContext(NonCancellable + io) { lifecycle.forget(address) }
            connection = null
            if (cancelled is TimeoutCancellationException) throw AdmissionUnavailable()
            throw cancelled
        }
        catch (error: AccountChanged) { throw error }
        catch (error: CredentialUnavailable) { throw error }
        catch (_: Exception) { throw AdmissionUnavailable() }
    }

    private fun newConnection(address: NodeAddress): AdmittedHomeNode {
        val lease = lifecycle.begin(address)
        val saved = lifecycle.saved(lease)
        return AdmittedHomeNode(lease, lifecycle, saved?.account).also { active ->
            if (saved != null) active.restore(node(address, saved.token))
        }
    }

    private suspend fun signIn(active: AdmittedHomeNode) {
        val attempt = Pending(active.lease.address, exchange())
        val url = attempt.exchange.begin(attempt.address)
        synchronized(callbackLock) { pending = attempt }
        try {
            withContext(main) { launch(url) }
            val callback = withTimeout(10 * 60 * 1000L) { attempt.callback.await() }
            withContext(io) {
                val credential = attempt.exchange.complete(callback)
                if (credential.address.origin != attempt.address.origin) throw AdmissionUnavailable()
                val admitted = node(credential.address, credential.token)
                val snapshot = admitted.inbox()
                if (snapshot.me.isGuest) throw AccountChanged()
                currentCoroutineContext().ensureActive()
                active.install(admitted, KeptCredential(credential.address, snapshot.me.account.id, credential.token))
            }
        } finally {
            attempt.exchange.cancel()
            synchronized(callbackLock) { if (pending === attempt) pending = null }
        }
    }

    override fun acceptCallback(intent: Intent): Boolean = synchronized(callbackLock) {
        val active = pending ?: return@synchronized false
        if (active.callback.isCompleted) return@synchronized false
        val callback = policy.callback(intent, active.address, active.exchange::matches) ?: return@synchronized false
        active.callback.complete(callback)
    }

    override suspend fun forget(address: NodeAddress) {
        synchronized(callbackLock) {
            pending?.takeIf { it.address.origin == address.origin }?.let {
                it.exchange.cancel()
                it.callback.cancel()
                pending = null
            }
        }
        gate.withLock {
            withContext(io) { lifecycle.forget(address) }
            if (connection?.lease?.address?.origin == address.origin) connection = null
        }
    }
}
