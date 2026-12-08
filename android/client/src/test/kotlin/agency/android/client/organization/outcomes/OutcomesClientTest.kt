package agency.android.client.organization.outcomes

import agency.android.client.about
import agency.android.client.fixture
import agency.android.client.node.*
import agency.android.client.release
import org.junit.Assert.*
import org.junit.Test

/** The org's numbers are the owner's alone: they are asked only where they may be, and a refusal stays its org's. */
class OutcomesClientTest {
    @Test fun aGuestAnUnlistedOrgAndABadAskAreNotSentToTheNode() {
        val guest = OutcomesFixture(guest = true)
        assertEquals(OutcomesRead.Denied, guest.client.org("acme", 90))
        assertTrue(guest.paths.isEmpty())
        val f = OutcomesFixture()
        assertEquals(OutcomesRead.Denied, f.client.org("outside", 90))
        assertEquals(OutcomesRead.Failed(Failure.INVALID_INPUT), f.client.org("../acme", 90))
        for (days in listOf(0, -1, 91, 1000)) assertEquals(OutcomesRead.Failed(Failure.INVALID_INPUT), f.client.org("acme", days))
        assertTrue(f.paths.isEmpty())
    }

    @Test fun theRouteAsksTheOrgsNumbersForTheDaysGivenAndNoCapabilityIsNeeded() {
        val f = OutcomesFixture()
        assertTrue(f.client.org("acme", 90) is OutcomesRead.Ready)
        f.body = outcomesSample().replace("\"org\": \"acme\"", "\"org\": \"lab\"")
        assertTrue(f.client.org("lab", 30) is OutcomesRead.Ready)
        assertEquals(listOf("/api/orgs/acme/outcomes?days=90", "/api/orgs/lab/outcomes?days=30"), f.paths)
    }

    @Test fun aRefusalIsRememberedForItsOrgAndOtherOrgsGoOn() {
        for (status in listOf(403, 404)) {
            val f = OutcomesFixture(); f.status = status
            repeat(2) { assertEquals(OutcomesRead.Denied, f.client.org("acme", 90)) }
            repeat(2) { assertEquals(OutcomesRead.Denied, f.client.org("acme", 30)) }
            assertEquals(1, f.paths.size)
            f.status = 200; f.body = outcomesSample().replace("\"org\": \"acme\"", "\"org\": \"lab\"")
            assertTrue(f.client.org("lab", 90) is OutcomesRead.Ready)
            assertEquals(2, f.paths.size)
        }
    }

    @Test fun theDaysAskedAreWholeBetweenOneAndNinetyAtBothEdges() {
        for (days in listOf(1, 2, 89, 90)) {
            val f = OutcomesFixture()
            assertTrue("$days", f.client.org("acme", days) is OutcomesRead.Ready)
            assertEquals(listOf("/api/orgs/acme/outcomes?days=$days"), f.paths)
        }
        for (days in listOf(0, 91, Int.MIN_VALUE, Int.MAX_VALUE)) {
            val f = OutcomesFixture()
            assertEquals("$days", OutcomesRead.Failed(Failure.INVALID_INPUT), f.client.org("acme", days))
            assertTrue(f.paths.isEmpty())
        }
    }

    @Test fun eachStatusIsReadAtTheEdgesOfItsRange() {
        val answers = mapOf<Int, (OutcomesRead) -> Boolean>(
            199 to { it == OutcomesRead.Failed(Failure.REJECTED) }, 200 to { it is OutcomesRead.Ready }, 201 to { it is OutcomesRead.Ready },
            298 to { it is OutcomesRead.Ready }, 299 to { it is OutcomesRead.Ready },
            300 to { it == OutcomesRead.Failed(Failure.NOT_ADMITTED) }, 301 to { it == OutcomesRead.Failed(Failure.NOT_ADMITTED) },
            398 to { it == OutcomesRead.Failed(Failure.NOT_ADMITTED) }, 399 to { it == OutcomesRead.Failed(Failure.NOT_ADMITTED) },
            400 to { it == OutcomesRead.Failed(Failure.REJECTED) }, 401 to { it == OutcomesRead.Failed(Failure.NOT_ADMITTED) },
            402 to { it == OutcomesRead.Failed(Failure.REJECTED) }, 403 to { it == OutcomesRead.Denied },
            404 to { it == OutcomesRead.Denied }, 405 to { it == OutcomesRead.Failed(Failure.REJECTED) },
            100 to { it == OutcomesRead.Failed(Failure.REJECTED) }, 600 to { it == OutcomesRead.Failed(Failure.REJECTED) })
        for ((status, expected) in answers) {
            val f = OutcomesFixture(); f.status = status
            val read = f.client.org("acme", 90)
            assertTrue("$status gave $read", expected(read))
        }
    }

    @Test fun failuresNeverExposeNodeTextAndCanBeReadAgain() {
        for (status in listOf(302, 401, 429, 500, 503)) {
            val f = OutcomesFixture(); f.status = status; f.body = "private node reason"
            val expected = OutcomesRead.Failed(if (status in listOf(302, 401)) Failure.NOT_ADMITTED else Failure.REJECTED)
            assertEquals(expected, f.client.org("acme", 90))
            assertFalse(f.client.org("acme", 90).toString().contains("private"))
            f.status = 200; f.body = outcomesSample()
            assertTrue(f.client.org("acme", 90) is OutcomesRead.Ready)
        }
        val f = OutcomesFixture(); f.offline = true
        assertEquals(OutcomesRead.Failed(Failure.TRANSPORT), f.client.org("acme", 90))
        f.offline = false; f.body = "{\"org\": \"acme\"}"
        assertEquals(OutcomesRead.Failed(Failure.INVALID_RESPONSE), f.client.org("acme", 90))
    }

    @Test fun anAnswerForAnotherOrgIsRefused() {
        val f = OutcomesFixture(); f.body = outcomesSample().replace("\"org\": \"acme\"", "\"org\": \"lab\"")
        assertEquals(OutcomesRead.Failed(Failure.INVALID_RESPONSE), f.client.org("acme", 90))
    }

    @Test fun theSharedSampleIsReadAsTheNodeGaveIt() {
        val read = OutcomesFixture().client.org("acme", 90) as OutcomesRead.Ready
        val outcomes = read.outcomes
        assertEquals(listOf("revenue", "activation", "lead-time"), outcomes.series.map { it.kpi.id })
        assertEquals(listOf("2026-11-11", "2026-11-24"), listOf(outcomes.from, outcomes.until))
        val revenue = outcomes.series[0]
        assertEquals(OutcomeKpi("revenue", "Monthly revenue", agency.android.client.organization.KpiUnit.MONEY, "JPY", GoodWhen.HIGHER), revenue.kpi)
        assertEquals(listOf(NumberOnDay("2026-11-20", 1350000.0, "Before the month's last invoices")), revenue.points)
        assertEquals(NumberOnDay("2026-10-31", 1200000.0, null), revenue.before)
        assertEquals(listOf(41.5, 43.2), outcomes.series[1].points.map { it.value })
        assertNull(outcomes.series[1].before)
        assertEquals(GoodWhen.LOWER, outcomes.series[2].kpi.goodWhen)
        assertEquals(emptyList<NumberOnDay>(), outcomes.series[2].points)
    }

    @Test fun nodeClientMakesTheOutcomesPortThroughTheSameHomeTransport() {
        val calls = mutableListOf<String>()
        val client = NodeClient(NodeTransport { path, _, posted ->
            calls.add(path); assertNull(posted)
            NodeResponse(200, when (path) {
                "/api/about" -> about
                "/api/me" -> fixture("me")
                "/api/orgs/acme/outcomes?days=90" -> outcomesSample()
                else -> error("Unexpected route")
            })
        }, release)
        val outcomes = client.organizations().unitPage.outcomes!!
        assertTrue(outcomes.org("acme", 90) is OutcomesRead.Ready)
        assertEquals(listOf("/api/about", "/api/me", "/api/orgs/acme/outcomes?days=90"), calls)
    }
}
