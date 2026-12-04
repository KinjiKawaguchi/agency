package agency.android.app.decisions

import agency.android.client.reading.Reading

import agency.android.app.*
import agency.android.app.admission.*
import agency.android.app.admission.credentials.CredentialUnavailable
import agency.android.app.desk.*
import agency.android.app.enrollment.*
import agency.android.app.signing.*
import agency.android.inbox.InboxRead
import java.io.File
import kotlinx.coroutines.*
import kotlinx.coroutines.test.*
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

@OptIn(ExperimentalCoroutinesApi::class)
class DecisionHomeRecoveryTest {
    @get:Rule val temporary = TemporaryFolder()
    private val fixture = OutboxFixture()
    private val directory get() = File(temporary.root, "decisions")
    private val other = fixture.scope.copy(origin = "http://127.0.0.1:4701")
    private fun store() = FileDecisionStore(directory, clock = fixture.clock, syncDirectory = {})
    private fun current(scope: KeyScope = fixture.scope) = File(directory, outboxFileName(scope))
    private fun legacy(scope: KeyScope = fixture.scope) = File(directory, scope.alias + ".json")
    private fun seedLegacy(scope: KeyScope = fixture.scope) {
        store().write(scope, listOf(fixture.kept.copy(home = scope.origin)))
        assertTrue(current(scope).renameTo(legacy(scope)))
    }

    @Test fun corruptSelectedAndOtherHomesDoNotBlockConfirmedRecoveryOrANewSignIn() = runTest {
        val dispatcher = StandardTestDispatcher(testScheduler)
        Dispatchers.setMain(dispatcher)
        val store = store()
        store.write(fixture.scope, listOf(fixture.kept))
        store.write(other, listOf(fixture.kept.copy(home = other.origin)))
        current(other).writeText("{")
        current().writeText("{")
        var unavailable = true
        val node = FakeNode()
        val keys = FakeKeys()
        val factory = HostDecisionFactory(store, keys, SigningFixture().keys,
            DecisionAuthentication { _, _ -> error("No signing expected") }, { true }, {}, fixture.clock, dispatcher)
        val model = HostModel(Admission { if (unavailable) throw CredentialUnavailable() else node },
            Enrollment(keys), dispatcher, factory)
        try {
            model.connect(fixture.scope.origin); advanceUntilIdle()
            assertEquals(HostProblem.KEPT_SIGN_IN, model.state.value.problem)
            model.departure.request(); advanceUntilIdle()
            model.departure.confirm(); advanceUntilIdle()
            assertEquals(HostState(), model.state.value)
            assertFalse(current().exists())
            assertEquals("{", current(other).readText())
            unavailable = false
            model.connect(fixture.scope.origin); advanceUntilIdle()
            assertTrue(model.state.value.read is Reading.Complete)
            assertNull(model.state.value.problem)
            assertTrue(node.sent.isEmpty())
        } finally { model.disconnect(); advanceUntilIdle(); Dispatchers.resetMain() }
    }

    @Test fun otherHomesUnsupportedVersionAndOversizedFileAreNotValidated() {
        val store = store()
        store.write(other, listOf(fixture.kept.copy(home = other.origin)))
        val saved = current(other).readText()
        for (bad in listOf(saved.replace("\"version\":1", "\"version\":2"), "x".repeat(4 * 1024 * 1024 + 1))) {
            current(other).writeText(bad)
            store.write(fixture.scope, listOf(fixture.kept))
            store.removeHome(fixture.scope.origin)
            assertEquals(bad, current(other).readText())
            assertFalse(current().exists())
        }
    }

    @Test fun validLegacyMigratesOnReadAndConfirmedRecoveryPreservesAnotherHome() {
        seedLegacy()
        seedLegacy(other)
        assertEquals(listOf(fixture.kept), store().read(fixture.scope))
        assertTrue(current().exists())
        assertFalse(legacy().exists())
        assertTrue(legacy(other).exists())
        // Exercise cleanup of a legacy file without requiring a successful account read first.
        assertTrue(current().renameTo(legacy()))
        store().removeHome(fixture.scope.origin)
        assertFalse(legacy().exists())
        assertEquals(1, store().read(other).size)
    }

    @Test fun unidentifiedLegacyDoesNotBlockAndCannotReviveAfterConfirmedDiscard() {
        seedLegacy()
        seedLegacy(other)
        val owned = legacy().readBytes()
        legacy().writeText("{")
        legacy(other).writeText("{")
        store().removeHome(fixture.scope.origin)
        assertEquals("{", legacy(other).readText())
        // Even if readable bytes reappear after process loss, the durable home marker forbids restoration.
        legacy().writeBytes(owned)
        assertTrue(store().read(fixture.scope).isEmpty())
        assertFalse(legacy().exists())
        assertThrows(OutboxUnavailable::class.java) { store().read(other) }
        store().write(fixture.scope, listOf(fixture.kept))
        assertEquals(listOf(fixture.kept), store().read(fixture.scope))
    }

    @Test fun anotherHomesMalformedLegacyFileDoesNotBlock() {
        seedLegacy(other)
        val saved = legacy(other).readText()
        for (bad in listOf(saved.replace("\"version\":1", "\"version\":2"),
            saved.replace(other.origin, fixture.scope.origin))) {
            seedLegacy()
            legacy(other).writeText(bad)
            val result = runCatching { store().removeHome(fixture.scope.origin) }
            assertTrue(result.isSuccess)
            assertFalse(legacy().exists())
            assertEquals(bad, legacy(other).readText())
            assertThrows(OutboxUnavailable::class.java) { store().read(other) }
        }
    }

    @Test fun failedMigrationKeepsTheOriginalFileForAnotherRead() {
        seedLegacy()
        val bytes = legacy().readBytes()
        val failing = FileDecisionStore(directory, clock = fixture.clock,
            syncFile = { throw IllegalStateException("fixture sync failure") }, syncDirectory = {})
        assertThrows(OutboxUnavailable::class.java) { failing.read(fixture.scope) }
        assertArrayEquals(bytes, legacy().readBytes())
        assertFalse(current().exists())
        assertEquals(listOf(fixture.kept), store().read(fixture.scope))
    }

    @Test fun failedRetirementSyncRefusesCleanupAndKeepsDecisions() {
        seedLegacy()
        val failing = FileDecisionStore(directory, clock = fixture.clock,
            syncFile = { throw IllegalStateException("fixture sync failure") }, syncDirectory = {})
        assertThrows(OutboxUnavailable::class.java) { failing.removeHome(fixture.scope.origin) }
        assertTrue(legacy().exists())
    }
}
