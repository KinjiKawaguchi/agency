package agency.android.client.pairing

import agency.android.client.node.Failure
import agency.android.client.node.NodeFailure
import org.junit.Assert.*
import org.junit.Test

/** What of the node's decision log is read for the count of undelivered decisions, and what refuses the whole answer. */
class DecisionLogReaderTest {
    private fun entry(org: String = "acme", signer: String? = "\"d-phone\"", kind: String = "queued", extra: String = "") =
        """{"org":"$org","team":"app","kind":"answer","target":"r1","title":"Ship it?","text":"yes",${signer?.let { "\"signer\":$it," } ?: ""}"state":{"kind":"$kind"$extra}}"""
    private fun log(vararg entries: String) = """{"entries":[${entries.joinToString(",")}]}"""
    private fun refused(body: String) = assertEquals(body.take(60), Failure.INVALID_RESPONSE, assertThrows(NodeFailure::class.java) { readDecisionLog(body) }.reason)

    @Test fun anEntryIsReadForItsOrgItsSignerAndWhetherTheNodeStillHoldsIt() {
        val read = readDecisionLog(log(entry(), entry(org = "other", signer = null), entry(kind = "applied"), entry(kind = "refused", extra = ""","message":"no"""")))
        assertEquals(
            listOf(LoggedDecision("acme", "d-phone", true), LoggedDecision("other", null, true), LoggedDecision("acme", "d-phone", false), LoggedDecision("acme", "d-phone", false)),
            read.entries,
        )
        assertFalse(read.isFull)
    }

    @Test fun anAnswerWithNoEntriesIsAnEmptyLog() {
        assertEquals(DecisionLog(emptyList(), false), readDecisionLog(log()))
    }

    @Test fun aLogOfTheMostEntriesIsFullAndOneOfMoreIsRefused() {
        assertTrue(readDecisionLog(log(*Array(200) { entry() })).isFull)
        assertFalse(readDecisionLog(log(*Array(199) { entry() })).isFull)
        refused(log(*Array(201) { entry() }))
    }

    @Test fun anEntryThatCannotBeReadRefusesTheWholeAnswer() {
        val good = entry()
        for (bad in listOf(
            entry(org = "Acme"), entry(org = "a/b"), entry(org = ""), entry(signer = "\"D-phone\""), entry(signer = "\"\""), entry(signer = "null"), entry(signer = "7"),
            entry(kind = "Queued"), entry(kind = ""), entry(kind = "q".repeat(21)), entry(kind = "queued1"),
            """{"org":"acme","state":{"kind":"queued"},"signer":"d-phone"}""".replace("\"org\":\"acme\",", ""),
            """{"org":"acme","signer":"d-phone"}""", """{"org":"acme","signer":"d-phone","state":"queued"}""", """{"org":"acme","signer":"d-phone","state":null}""", "null", "[]", "7",
        )) refused(log(good, bad))
        for (body in listOf("", "not json", "[]", "null", """{"entries":null}""", """{"entries":{}}""", "{}")) refused(body)
    }

    @Test fun aKindOfTheMostLettersIsReadAndAnythingElseOfItIsLeftUnread() {
        assertEquals(listOf(LoggedDecision("acme", "d-phone", false)), readDecisionLog(log(entry(kind = "q".repeat(20)))).entries)
        val noisy = """{"org":"acme","signer":"d-phone","state":{"kind":"queued","message":"x"},"text":"a","unknown":[1],"relayedFor":{"id":"s","label":"Seat"}}"""
        assertEquals(listOf(LoggedDecision("acme", "d-phone", true)), readDecisionLog(log(noisy)).entries)
    }
}
