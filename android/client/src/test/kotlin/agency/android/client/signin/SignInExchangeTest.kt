package agency.android.client.signin

import agency.android.client.node.*
import agency.android.client.release
import java.net.URI
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

class SignInExchangeTest {
    @Test fun handoffPinsIndependentEntropyAndTheNodeChallenge() {
        val fixture = SignInFixture()
        val request = fixture.start()
        assertEquals("${fixture.address.origin}/app/handoff?state=$STATE&challenge=$CHALLENGE&via=link", request.url)
        assertFalse(request.url.contains(VERIFIER))
        assertEquals(2, fixture.draws)
        assertEquals(fixture.address, request.address)
        assertFalse(request.toString().contains(STATE))
        assertFalse(fixture.exchange.toString().contains(VERIFIER))
    }

    @Test fun publicConstructorUsesFreshRandomness() {
        val exchange = SignInExchange(release) { true }
        val one = exchange.begin(NodeAddress.parse("https://node.example"))
        val two = exchange.begin(one.address)
        assertNotEquals(one.url, two.url)
        assertTrue(one.url.matches(Regex("https://node.example/app/handoff\\?state=[A-Za-z0-9_-]{43}&challenge=[A-Za-z0-9_-]{43}&via=link")))
        exchange.cancel()
    }

    @Test fun admissionRequiresHttpsAndPlatformVerification() {
        val refused = SignInFixture(verified = false)
        fails(SignInProblem.NOT_VERIFIED) { refused.start() }
        val fixture = SignInFixture()
        fails(SignInProblem.NOT_VERIFIED) { fixture.exchange.begin(NodeAddress.parse("http://127.0.0.1:4700")) }
        assertEquals(0, refused.draws)
        assertEquals(0, fixture.draws)
    }

    @Test fun entropyMustContainExactly32BytesPerDraw() {
        for (size in listOf(0, 31, 33)) {
            val exchange = SignInExchange(release, { true }, { error("No HTTP") }, { ByteArray(size) }, { 0L })
            fails(SignInProblem.NOT_VERIFIED) { exchange.begin(NodeAddress.parse("https://node.example")) }
        }
    }

    @Test fun codeIsRedeemedOnceAtItsOriginalOriginWithoutAdmissionHeaders() {
        val fixture = SignInFixture()
        val request = fixture.start()
        val credential = fixture.exchange.complete(callback(request))
        assertEquals(fixture.address, fixture.destination)
        assertEquals(fixture.address, credential.address)
        assertEquals("fixture.credential", credential.token)
        assertEquals("/app/redeem", fixture.path)
        assertEquals(mapOf("x-agency-client" to release.header, "x-agency-client-api" to "1"), fixture.headers)
        assertEquals("""{"code":"$CODE","verifier":"$VERIFIER"}""", fixture.body)
        assertFalse(credential.toString().contains(credential.token))
        fails(SignInProblem.NOT_PENDING) { fixture.exchange.complete(callback(request)) }
        assertEquals(1, fixture.calls)
    }

    @Test fun malformedCallbacksDoNotBurnTheValidAttempt() {
        val fixture = SignInFixture()
        val good = callback(fixture.start())
        val bad = listOf(
            good.replace("https:", "http:"), good.replace("node.example", "other.example"),
            good.replace("node.example", "node.example.evil"), good.replace("node.example", "user@node.example"),
            good.replace("node.example", "node.example:444"), good.replace("/app/callback", "/app/callback/"),
            good.replace("/app/callback", "/app/%63allback"), good.replace("#", "?q=1#"),
            good.replace("#", "?#"), good + "&extra=value", good + "&", good + "&state=$STATE",
            good.replace("state=$STATE", "state=${"x".repeat(43)}"), good.replace("state=", "state"),
            good.replace("code=$CODE", "code=${"x".repeat(42)}"), good.replace("code=", "token="),
            good.replace("code=", "code=%20"), good.replace("state=", "code="),
            "agency-signin://callback#code=$CODE&state=$STATE", "not a URI", good.substringBefore('#'), good + "x".repeat(4096),
        )
        for (value in bad) fails(SignInProblem.INVALID_CALLBACK) { fixture.exchange.complete(value) }
        assertEquals(0, fixture.calls)
        fixture.exchange.complete(good)
        assertEquals(1, fixture.calls)
    }

    @Test fun callbackAcceptsFieldOrderAndEquivalentDefaultHttpsPort() {
        val fixture = SignInFixture()
        fixture.start()
        fixture.exchange.complete("HTTPS://NODE.EXAMPLE:443/app/callback#state=$STATE&code=$CODE")
        assertEquals(1, fixture.calls)
    }

    @Test fun callbackPortMustMatchTheStartedOrigin() {
        val fixture = SignInFixture(address = NodeAddress.parse("https://node.example:8443"))
        val request = fixture.start()
        fails(SignInProblem.INVALID_CALLBACK) { fixture.exchange.complete(callback(request).replace(":8443", "")) }
        fixture.exchange.complete(callback(request))
        assertEquals(fixture.address, fixture.destination)
    }

    @Test fun cancelledAndReplacedAttemptsCannotRedeem() {
        val fixture = SignInFixture()
        val first = fixture.start()
        fixture.exchange.cancel()
        fails(SignInProblem.NOT_PENDING) { fixture.exchange.complete(callback(first)) }
        val second = fixture.start()
        val third = fixture.start()
        fails(SignInProblem.INVALID_CALLBACK) { fixture.exchange.complete(callback(second)) }
        fixture.exchange.complete(callback(third))
        assertEquals(1, fixture.calls)
    }

    @Test fun refusedReplacementAlsoInvalidatesTheOldAttempt() {
        val fixture = SignInFixture()
        val request = fixture.start()
        fails(SignInProblem.NOT_VERIFIED) { fixture.exchange.begin(NodeAddress.parse("http://127.0.0.1:4700")) }
        fails(SignInProblem.NOT_PENDING) { fixture.exchange.complete(callback(request)) }
    }

    @Test fun expiryAndClockRegressionClearPendingSecrets() {
        for (elapsed in listOf(-1L, SignInExchange.LIFETIME_MILLIS, SignInExchange.LIFETIME_MILLIS + 1)) {
            val fixture = SignInFixture()
            val request = fixture.start()
            fixture.clock = elapsed
            fails(SignInProblem.EXPIRED) { fixture.exchange.complete(callback(request)) }
            fixture.clock = 0
            fails(SignInProblem.NOT_PENDING) { fixture.exchange.complete(callback(request)) }
            assertEquals(0, fixture.calls)
        }
        val fixture = SignInFixture()
        val request = fixture.start()
        fixture.clock = SignInExchange.LIFETIME_MILLIS - 1
        fixture.exchange.complete(callback(request))
    }

    @Test fun everyRefusalConsumesTheCodeWithoutReturningBodyDetails() {
        for (status in listOf(201, 204, 301, 302, 303, 307, 308, 400, 401, 403, 404, 429, 500)) {
            val fixture = SignInFixture()
            val request = fixture.start()
            fixture.response = NodeResponse(status, """{"token":"private.fixture.body"}""")
            val failure = fails(SignInProblem.REJECTED) { fixture.exchange.complete(callback(request)) }
            assertFalse(failure.toString().contains("private.fixture.body"))
            assertNull(failure.cause)
            fails(SignInProblem.NOT_PENDING) { fixture.exchange.complete(callback(request)) }
            assertEquals(1, fixture.calls)
        }
    }

    @Test fun invalidCredentialsNeverReachTheHost() {
        val invalid = listOf("{}", "null", "[]", "not JSON", """{"token":null}""", """{"token":1}""",
            """{"token":true}""", """{"token":{}}""", """{"token":[]}""") +
            listOf("", "a b", "a\nb", "a\rb", "\u0000", "\u007f", "é", "x".repeat(16385)).map {
                buildJsonObject { put("token", it) }.toString()
            }
        for (body in invalid) {
            val fixture = SignInFixture()
            val request = fixture.start()
            fixture.response = NodeResponse(200, body)
            fails(SignInProblem.INVALID_RESPONSE) { fixture.exchange.complete(callback(request)) }
            fails(SignInProblem.NOT_PENDING) { fixture.exchange.complete(callback(request)) }
        }
    }

    @Test fun ordinaryReplyExtensionsAreAccepted() {
        val fixture = SignInFixture()
        val request = fixture.start()
        fixture.response = NodeResponse(200, """{"token":"fixture","future":{"key":true}}""")
        assertEquals("fixture", fixture.exchange.complete(callback(request)).token)
    }

    @Test fun transportFailuresAreRedactedAndNeverAutomaticallyRetried() {
        val fixture = SignInFixture()
        val request = fixture.start()
        fixture.onExchange = { error("private fixture credential") }
        val failure = fails(SignInProblem.TRANSPORT) { fixture.exchange.complete(callback(request)) }
        assertNull(failure.cause)
        assertFalse(failure.toString().contains("private fixture"))
        fails(SignInProblem.NOT_PENDING) { fixture.exchange.complete(callback(request)) }
        assertEquals(1, fixture.calls)
    }

    @Test fun duplicateCallbackCannotRedeemWhileTheFirstRequestIsRunning() {
        duringRedemption { fixture, request ->
            fails(SignInProblem.NOT_PENDING) { fixture.exchange.complete(callback(request)) }
            assertEquals(1, fixture.calls)
        }
    }

    @Test fun cancellationDiscardsAnInFlightCredential() {
        duringRedemption(SignInProblem.NOT_PENDING) { fixture, _ -> fixture.exchange.cancel() }
    }

    @Test fun expiryDiscardsAnInFlightCredential() {
        duringRedemption(SignInProblem.EXPIRED) { fixture, _ -> fixture.clock = SignInExchange.LIFETIME_MILLIS }
    }

    @Test fun replacementDiscardsAnInFlightCredentialWithoutClearingItsSuccessor() {
        var next: SignInRequest? = null
        val fixture = duringRedemption(SignInProblem.NOT_PENDING) { fixture, _ ->
            next = fixture.exchange.begin(NodeAddress.parse("https://other.example"))
        }
        fixture.onExchange = {}
        val credential = fixture.exchange.complete(callback(next!!))
        assertEquals("https://other.example", credential.address.origin)
        assertEquals(2, fixture.calls)
    }

    private fun duringRedemption(
        expected: SignInProblem? = null,
        action: (SignInFixture, SignInRequest) -> Unit,
    ): SignInFixture {
        val fixture = SignInFixture()
        val request = fixture.start()
        val entered = CountDownLatch(1)
        val finish = CountDownLatch(1)
        val executor = Executors.newSingleThreadExecutor()
        fixture.onExchange = { entered.countDown(); check(finish.await(5, TimeUnit.SECONDS)) }
        try {
            val result = executor.submit<SignInProblem?> {
                try { fixture.exchange.complete(callback(request)); null } catch (failure: SignInFailure) { failure.problem }
            }
            assertTrue(entered.await(5, TimeUnit.SECONDS))
            action(fixture, request)
            finish.countDown()
            assertEquals(expected, result.get(5, TimeUnit.SECONDS))
            return fixture
        } finally {
            finish.countDown()
            executor.shutdownNow()
        }
    }
}

internal const val STATE = "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8"
internal const val VERIFIER = "ICEiIyQlJicoKSorLC0uLzAxMjM0NTY3ODk6Ozw9Pj8"
// SHA-256 of the verifier's UTF-8, independently pinned by the shared Apple exchange tests.
internal const val CHALLENGE = "zwkx4Wi0nph1A8rxivb-JTtrPYKoEAjD6OHuZ8fI3FU"
internal val CODE = "c".repeat(43)

internal fun callback(request: SignInRequest): String {
    val state = URI(request.url).rawQuery.split('&').first().substringAfter('=')
    return "${request.address.origin}/app/callback#code=$CODE&state=$state"
}

internal fun fails(problem: SignInProblem, action: () -> Unit): SignInFailure =
    assertThrows(SignInFailure::class.java, action).also { assertEquals(problem, it.problem) }

internal class SignInFixture(
    verified: Boolean = true,
    val address: NodeAddress = NodeAddress.parse("https://node.example"),
) {
    var draws = 0
    @Volatile var clock = 0L
    var destination: NodeAddress? = null
    var calls = 0
    var path: String? = null
    var headers: Map<String, String>? = null
    var body: String? = null
    var response = NodeResponse(200, """{"token":"fixture.credential"}""")
    var onExchange: () -> Unit = {}
    val exchange = SignInExchange(release, { verified }, { node ->
        destination = node
        NodeTransport { path, headers, body ->
            calls++
            this.path = path; this.headers = headers; this.body = body
            onExchange()
            response
        }
    }, { val start = draws++ * 32; ByteArray(32) { (start + it).toByte() } }, { clock })
    fun start() = exchange.begin(address)
}
