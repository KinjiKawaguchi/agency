package agency.android.inbox.item.explanation.page

import org.junit.Assert.assertEquals
import org.junit.Test

/** What the proxy override of the page process holds: one rule, the dead end, and no bypass of any kind but the removal of the web view's own implicit rules. */
class PageProxyConfigTest {
    private val config = PageProxy.deadEndConfig()

    @Test fun theOnlyProxyRuleIsTheDeadEnd() {
        assertEquals(listOf(PageProxy.DEAD_END), config.proxyRules.map { it.url })
    }

    @Test fun theWebViewsOwnImplicitRulesAreRemovedAndNothingElseBypassesTheProxy() {
        assertEquals(listOf("<-loopback>"), config.bypassRules)
        assertEquals(false, config.isReverseBypassEnabled)
    }
}
