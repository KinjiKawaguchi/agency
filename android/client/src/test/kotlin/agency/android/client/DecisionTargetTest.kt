package agency.android.client

import agency.android.client.inbox.validDecisionTarget
import org.junit.Assert.*
import org.junit.Test

class DecisionTargetTest {
    @Test fun acceptsTheExactProtocolAlphabetAndBothLengthLimits() {
        listOf("a", "Z9._#-", "a".repeat(120)).forEach { assertTrue(validDecisionTarget(it)) }
    }

    @Test fun refusesEmptyOversizedUnicodeAndHiddenOrStructuralCharacters() {
        listOf("", "a".repeat(121), " a", "a ", "a\n", "a/b", "a:b", "a?b", "a\\b", "あ", "a\u0000", "a\u200b")
            .forEach { assertFalse(validDecisionTarget(it)) }
    }
}
