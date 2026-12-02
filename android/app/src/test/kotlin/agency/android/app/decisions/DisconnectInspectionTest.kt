package agency.android.app.decisions

import agency.android.inbox.decision.*
import java.time.Clock
import java.time.ZoneOffset
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.*
import org.junit.Assert.*
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class DisconnectInspectionTest {
    @Test fun countsOnlyThisScopesUnconfirmedDecisionsAndExcludesRefusalAndExpiry() = runTest {
        val fixture = OutboxFixture()
        val signIn = OutboxFixture().kept.copy(phase = KeptPhase.SIGN_IN)
        val unknown = OutboxFixture().kept.copy(phase = KeptPhase.UNEXPECTED)
        val store = MemoryDecisionStore().apply {
            entries = listOf(fixture.kept, signIn, unknown,
                OutboxFixture().kept.copy(phase = KeptPhase.REFUSED),
                OutboxFixture().kept.copy(phase = KeptPhase.EXPIRED),
                OutboxFixture().kept.copy(account = "bob"),
                OutboxFixture().kept.copy(home = "http://127.0.0.1:4701"))
        }
        val dispatcher = StandardTestDispatcher(testScheduler)
        assertEquals(setOf(fixture.kept.commandId, signIn.commandId, unknown.commandId),
            inspectKeptDecisions(store, fixture.scope, fixture.clock, dispatcher))
        val expired = Clock.fixed(fixture.at.plusSeconds(604801), ZoneOffset.UTC)
        assertEquals(emptySet<String>(), inspectKeptDecisions(store, fixture.scope, expired, dispatcher))
    }

    @Test fun corruptOrUnreadableRecordsNeverProduceAZeroCount() = runTest {
        val fixture = OutboxFixture()
        val dispatcher = StandardTestDispatcher(testScheduler)
        val store = MemoryDecisionStore().apply { entries = listOf(fixture.kept.copy(document = "invalid")) }
        assertNull(inspectKeptDecisions(store, fixture.scope, fixture.clock, dispatcher))
        val unreadable = object : DecisionStore by store {
            override fun read(scope: agency.android.app.enrollment.KeyScope): List<KeptDecision> = throw OutboxUnavailable()
        }
        assertNull(inspectKeptDecisions(unreadable, fixture.scope, fixture.clock, dispatcher))
    }
}
