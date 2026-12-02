package agency.android.client.signin

import org.junit.Assert.*
import org.junit.Test

class CallbackPreflightTest {
    @Test fun onlyAnActiveExactCallbackPassesWithoutConsumingItOrDoingIo() {
        val fixture = SignInFixture()
        assertFalse(fixture.exchange.matchesCallback("https://example.test/app/callback"))
        val good = callback(fixture.start())
        for (bad in listOf(good.replace("state=", "other="), good.replace("/app/callback", "/app/callback/"),
            good.replace("node.example", "other.example.test"), good.replace("state=$STATE", "state=${"x".repeat(43)}"))) {
            assertFalse(fixture.exchange.matchesCallback(bad))
        }
        assertTrue(fixture.exchange.matchesCallback(good))
        assertTrue(fixture.exchange.matchesCallback(good))
        assertEquals(0, fixture.calls)
        fixture.onExchange = { assertFalse(fixture.exchange.matchesCallback(good)) }
        fixture.exchange.complete(good)
        assertFalse(fixture.exchange.matchesCallback(good))
        assertEquals(1, fixture.calls)
    }

    @Test fun cancelledReplacedAndExpiredAttemptsFailPreflight() {
        val fixture = SignInFixture()
        val first = callback(fixture.start())
        fixture.exchange.cancel()
        assertFalse(fixture.exchange.matchesCallback(first))
        val second = callback(fixture.start())
        val third = callback(fixture.start())
        assertFalse(fixture.exchange.matchesCallback(second))
        fixture.clock = SignInExchange.LIFETIME_MILLIS
        assertFalse(fixture.exchange.matchesCallback(third))
        fixture.clock = 0
        assertFalse(fixture.exchange.matchesCallback(third))
        assertEquals(0, fixture.calls)
    }
}
