package agency.android.organization.goal

import agency.android.organization.goal.numbers.EntryOutcome
import agency.android.organization.goal.numbers.NumberEntryActions
import java.time.LocalDate
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.asCoroutineDispatcher
import org.junit.After
import org.junit.Assert.*
import org.junit.Test

/** One entry is under way at a time: a second save while one is out sends nothing, whatever the form does about its button. */
class NumberEntryActionsTest {
    private val day = LocalDate.of(2026, 11, 24)
    private val reads = Executors.newSingleThreadExecutor()

    @After fun stopReads() { reads.shutdownNow() }

    private fun actions(fake: FakeNumbers, ended: () -> Unit = {}) =
        NumberEntryActions(fake, "acme", CoroutineScope(Dispatchers.Unconfined), reads.asCoroutineDispatcher(), ended)

    private fun awaitIdle(actions: NumberEntryActions) {
        val limit = System.nanoTime() + TimeUnit.SECONDS.toNanos(5)
        while (actions.isWorking) { assertTrue("the entry did not end", System.nanoTime() < limit); Thread.sleep(5) }
    }

    @Test fun aSecondSaveWhileOneIsUnderWaySendsNothing() {
        val fake = FakeNumbers(); fake.gate = CountDownLatch(1)
        val actions = actions(fake)
        actions.save("revenue", day, "5", day)
        actions.save("revenue", day, "6", day)
        actions.save("activation", day, "7", day)
        assertTrue(actions.isWorking)
        fake.gate!!.countDown()
        awaitIdle(actions)
        // A save the guard let through would be queued behind the first one: wait for every task to run before the enters are counted.
        reads.shutdown()
        assertTrue(reads.awaitTermination(5, TimeUnit.SECONDS))
        assertEquals(1, fake.entered.size)
        assertEquals("5", fake.entered.single().value.toPlainString())
        assertTrue((actions.result?.outcome) is EntryOutcome.Saved)
    }

    @Test fun onceTheEntryHasEndedTheNextOneIsSent() {
        val fake = FakeNumbers()
        val actions = actions(fake)
        actions.save("revenue", day, "5", day)
        awaitIdle(actions)
        actions.save("revenue", day, "6", day)
        awaitIdle(actions)
        assertEquals(listOf("5", "6"), fake.entered.map { it.value.toPlainString() })
    }

    @Test fun aMistakeSendsNothingAndLeavesTheNextSaveFree() {
        val fake = FakeNumbers()
        val actions = actions(fake)
        actions.save("revenue", day, "1e3", day)
        assertFalse(actions.isWorking)
        assertTrue(fake.entered.isEmpty())
        actions.save("revenue", day, "5", day)
        awaitIdle(actions)
        assertEquals(1, fake.entered.size)
    }
}
