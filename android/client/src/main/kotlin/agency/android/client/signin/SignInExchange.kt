package agency.android.client.signin

import agency.android.client.node.AppRelease
import agency.android.client.node.HttpNodeTransport
import agency.android.client.node.NodeAddress
import agency.android.client.node.NodeTransport
import java.security.MessageDigest
import java.security.SecureRandom
import java.util.Base64

/** A browser handoff, never an admission credential. Do not log its URL. */
class SignInRequest internal constructor(val address: NodeAddress, val url: String) {
    override fun toString() = "SignInRequest(redacted)"
}

/** Keep only in the platform's protected credential store; never log [token]. */
class SignInCredential internal constructor(val address: NodeAddress, val token: String) {
    override fun toString() = "SignInCredential(redacted)"
}

enum class SignInProblem { NOT_VERIFIED, INVALID_CALLBACK, NOT_PENDING, EXPIRED, REJECTED, INVALID_RESPONSE, TRANSPORT }

/** No callback, response body, verifier or credential is included in an error or its cause. */
class SignInFailure(val problem: SignInProblem) : Exception(problem.name)

/**
 * One active browser sign-in. The platform must verify the HTTPS host's App Link before [begin].
 * [complete] blocks on network I/O; call it on the app's I/O dispatcher. Cancel on leaving sign-in.
 * A returned credential still needs the host's current-session and account checks before admission.
 */
class SignInExchange internal constructor(
    private val release: AppRelease,
    private val isVerifiedAppLink: (NodeAddress) -> Boolean,
    private val transport: (NodeAddress) -> NodeTransport,
    private val randomBytes: () -> ByteArray,
    private val nowMillis: () -> Long,
) {
    constructor(release: AppRelease, isVerifiedAppLink: (NodeAddress) -> Boolean) : this(
        release, isVerifiedAppLink, ::HttpNodeTransport,
        { ByteArray(32).also { SecureRandom().nextBytes(it) } },
        { System.nanoTime() / 1_000_000 },
    )

    private class Attempt(
        val address: NodeAddress, val state: String, val verifier: String, val started: Long,
        val redeeming: Boolean = false,
    ) {
        fun redeeming() = Attempt(address, state, verifier, started, true)
    }

    private val lock = Any()
    private var current: Attempt? = null

    /** Replacing a sign-in invalidates its callback and any redemption already in flight. */
    fun begin(address: NodeAddress): SignInRequest = synchronized(lock) {
        current = null
        checkSignIn(address.origin.startsWith("https://") && isVerifiedAppLink(address), SignInProblem.NOT_VERIFIED)
        val state = randomSecret()
        val verifier = randomSecret()
        val challenge = encode(MessageDigest.getInstance("SHA-256").digest(verifier.toByteArray(Charsets.UTF_8)))
        current = Attempt(address, state, verifier, nowMillis())
        SignInRequest(address, "${address.origin}/app/handoff?state=$state&challenge=$challenge&via=link")
    }

    fun cancel() = synchronized(lock) { current = null }

    /** Preflight for an exported callback activity. Complete still checks again under the same lock. */
    fun matchesCallback(callback: String): Boolean = synchronized(lock) {
        val pending = current ?: return@synchronized false
        if (pending.redeeming) return@synchronized false
        try {
            checkLifetime(pending)
            callbackCode(callback, pending.address, pending.state)
            true
        } catch (_: SignInFailure) { false }
    }

    /** Invalid callbacks leave the current attempt intact; one valid callback consumes it even on refusal. */
    fun complete(callback: String): SignInCredential {
        val (attempt, code) = synchronized(lock) {
            val pending = current ?: throw SignInFailure(SignInProblem.NOT_PENDING)
            checkLifetime(pending)
            checkSignIn(!pending.redeeming, SignInProblem.NOT_PENDING)
            val code = callbackCode(callback, pending.address, pending.state)
            val taken = pending.redeeming()
            current = taken
            taken to code
        }
        try {
            val token = redeem(transport(attempt.address), code, attempt.verifier, release)
            return synchronized(lock) {
                checkSignIn(current === attempt, SignInProblem.NOT_PENDING)
                checkLifetime(attempt)
                SignInCredential(attempt.address, token)
            }
        } catch (failure: SignInFailure) {
            throw failure
        } catch (_: Exception) {
            throw SignInFailure(SignInProblem.TRANSPORT)
        } finally {
            synchronized(lock) { if (current === attempt) current = null }
        }
    }

    private fun checkLifetime(attempt: Attempt) {
        val elapsed = nowMillis() - attempt.started
        if (elapsed !in 0 until LIFETIME_MILLIS) {
            current = null
            throw SignInFailure(SignInProblem.EXPIRED)
        }
    }

    private fun randomSecret(): String {
        val bytes = randomBytes()
        checkSignIn(bytes.size == 32, SignInProblem.NOT_VERIFIED)
        return encode(bytes)
    }

    override fun toString() = "SignInExchange(redacted)"

    companion object {
        /** Browser interaction limit; the node separately expires each issued code after 60 seconds. */
        const val LIFETIME_MILLIS = 10 * 60 * 1000L
        private fun encode(bytes: ByteArray) = Base64.getUrlEncoder().withoutPadding().encodeToString(bytes)
    }
}

internal fun checkSignIn(condition: Boolean, problem: SignInProblem) {
    if (!condition) throw SignInFailure(problem)
}
