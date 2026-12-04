package agency.android.client.organization.budget

import agency.android.client.node.Failure
import org.junit.Assert.*
import org.junit.Test

/** Criteria for #2285: thresholds belong to home sources, unknown usage is not zero. */
class FundingAnswersTest {
    @Test fun usageResetThresholdAndUnknownUsageSurviveReading() {
        val f = BudgetFixture()
        val funding = (f.reader.funding("acme") as BudgetRead.Ready).value
        assertEquals(mapOf("one" to 90), funding.thresholds)
        val home = funding.nodes.single(); assertTrue(home.isHome)
        val source = (home.reading as FundingReading.Read).sources.single()
        assertEquals(91, source.windows.single().utilization)
        assertEquals("2026-11-30T00:00:00Z", source.windows.single().resetsAt)
        f.body = fundingBody(source(windows = ""))
        assertTrue(((f.reader.funding("acme") as BudgetRead.Ready).value.nodes.single().reading as FundingReading.Read).sources.single().windows.isEmpty())
    }
    @Test fun nodeStatesDoNotInventSubscriptionsOrExposeRawReason() {
        for ((state, extra, expected) in listOf(
            Triple("notShown", "", FundingReading.NotShown),
            Triple("notOffered", ",\"release\":\"1.0\"", FundingReading.NotOffered),
            Triple("unreachable", ",\"reason\":\"private node text\"", FundingReading.Unreachable))) {
            val f = BudgetFixture(); f.body = fundingBody().replace("\"state\":\"read\"", "\"state\":\"$state\"$extra")
            val value = (f.reader.funding("acme") as BudgetRead.Ready).value
            assertEquals(expected, value.nodes.single().reading); assertFalse(value.toString().contains("private node text"))
        }
    }
    @Test fun malformedFundingIsFailedNeverEmpty() {
        val f = BudgetFixture(); val good = fundingBody()
        val bad = listOf(good.replace("\"isHome\":true", "\"isHome\":false"),
            good.replace("\"isHome\":true", "\"isHome\":\"true\""),
            fundingBody("${source()},${source()}"), fundingBody(source("$usage,$usage")),
            good.replace(":168,", ":5,"), good.replace(":91,", ":1001,"),
            good.replace(":91,", ":-1,"), good.replace(":91,", ":1.5,"),
            good.replace("2026-11-30T00:00:00Z", "unreadable"),
            good.replace("\"subscription\"", "\"future\""), good.replace("\"read\"", "\"future\""),
            good.replace(":90}", ":0}"), good.replace(":90}", ":101}"),
            good.replace("\"thresholds\":[", "\"thresholds\":[{\"source\":\"one\",\"sevenDayThreshold\":80},"),
            good.replace("\"nodes\":[", "\"nodes\":[{\"node\":{\"origin\":\"https://home.example.test\",\"label\":\"Copy\"},\"isHome\":false,\"state\":\"notShown\"},"))
        for (body in bad) { f.body = body; assertEquals(body, BudgetRead.Failed(Failure.INVALID_RESPONSE), f.reader.funding("acme")) }
    }
}
