package agency.android.client.organization.budget

import agency.android.client.node.*
import org.junit.Assert.*
import org.junit.Test

/** Criteria for #2836: the funding answer is checked whole, as the web's `readBudgetFunding`, and kept as the node gave it. */
class FundingReaderTest {
    private val answer = """{"funding":{"nodes":[
        {"node":{"origin":"https://alice.example","label":"alice"},"isHome":true,"state":"read","sources":[
          {"id":"max","label":"Max","kind":"subscription","windows":[
            {"name":"sevenDay","lengthHours":168,"utilization":62,"resetsAt":"2026-11-27T00:00:00Z","forecast":{"projectedAtReset":91,"status":"onPace","hasPace":true}},
            {"name":"fiveHour","lengthHours":5,"utilization":120,"resetsAt":"2026-11-24T14:00:00Z","forecast":{"projectedAtReset":130,"status":"willRunOut","fullAt":"2026-11-24T13:00:00Z"}}],
           "readAt":"2026-11-24T11:55:00Z","sameAs":[{"origin":"https://bob.example","source":"team-max"}]},
          {"id":"key","label":"API key","kind":"apiKey","windows":[],"sameAs":[]}]},
        {"node":{"origin":"https://bob.example","label":"bob"},"isHome":false,"state":"read","sources":[
          {"id":"team-max","label":"Team Max","kind":"subscription","windows":[{"name":"sevenDay","lengthHours":168,"utilization":40,"resetsAt":"2026-11-28T00:00:00Z"}],
           "sameAs":[{"origin":"https://alice.example","source":"max"}]}]},
        {"node":{"origin":"https://carol.example","label":"carol"},"isHome":false,"state":"unreachable","reason":"No answer","code":"couldNotReach"},
        {"node":{"origin":"https://dave.example","label":"dave"},"isHome":false,"state":"notShown"},
        {"node":{"origin":"https://erin.example","label":"erin"},"isHome":false,"state":"notOffered","release":"0.6.0"}]},
      "thresholds":[{"source":"max","sevenDayThreshold":80}],"merged":12}"""

    @Test fun everyStateIsReadAsTheNodeGaveIt() {
        val read = readBudgetFunding(answer)
        assertEquals(listOf("alice", "bob", "carol", "dave", "erin"), read.nodes.map { it.label })
        assertEquals(listOf(true, false, false, false, false), read.nodes.map { it.isHome })
        assertEquals(listOf(NodeFundingState.Unreachable, NodeFundingState.NotShown, NodeFundingState.NotOffered("0.6.0")),
            read.nodes.drop(2).map { it.state })
        val home = read.nodes[0].state as NodeFundingState.Read
        assertEquals(FundingSource("max", "Max", FundingKind.SUBSCRIPTION, listOf(
            UsageWindow(WindowName.SEVEN_DAY, 62, "2026-11-27T00:00:00Z", WindowForecast(91, ForecastStatus.ON_PACE, null, true)),
            UsageWindow(WindowName.FIVE_HOUR, 120, "2026-11-24T14:00:00Z", WindowForecast(130, ForecastStatus.WILL_RUN_OUT, "2026-11-24T13:00:00Z", null))),
            "2026-11-24T11:55:00Z", listOf(SameSource("https://bob.example", "team-max"))), home.sources[0])
        assertEquals(FundingSource("key", "API key", FundingKind.API_KEY, emptyList(), null, emptyList()), home.sources[1])
        assertEquals(listOf(SameSource("https://alice.example", "max")), (read.nodes[1].state as NodeFundingState.Read).sources[0].sameAs)
        assertEquals(listOf(FundingThreshold("max", 80)), read.thresholds)
    }

    @Test fun anAnswerTheScreenCannotReadWholeIsRefused() {
        val malformed = listOf(
            "\"isHome\":true" to "\"isHome\":false",
            "\"isHome\":false,\"state\":\"notShown\"" to "\"isHome\":true,\"state\":\"notShown\"",
            "\"isHome\":true" to "\"isHome\":\"true\"",
            "\"state\":\"notShown\"" to "\"state\":\"hidden\"",
            "\"release\":\"0.6.0\"" to "\"release\":\"\"",
            "\"reason\":\"No answer\"" to "\"reason\":3",
            "\"origin\":\"https://dave.example\"" to "\"origin\":\"https://carol.example\"",
            "\"label\":\"dave\"" to "\"label\":\"\"",
            "\"kind\":\"apiKey\"" to "\"kind\":\"card\"",
            "\"id\":\"key\"" to "\"id\":\"max\"",
            "\"label\":\"Max\"" to "\"label\":\"\"",
            "\"lengthHours\":5" to "\"lengthHours\":168",
            "\"name\":\"fiveHour\",\"lengthHours\":5" to "\"name\":\"sevenDay\",\"lengthHours\":168",
            "\"name\":\"fiveHour\"" to "\"name\":\"day\"",
            "\"utilization\":120" to "\"utilization\":1001",
            "\"utilization\":62" to "\"utilization\":62.5",
            "\"utilization\":62" to "\"utilization\":-1",
            "\"utilization\":40" to "\"utilization\":\"40\"",
            "\"resetsAt\":\"2026-11-27T00:00:00Z\"" to "\"resetsAt\":\"2026-11-27\"",
            "\"status\":\"onPace\"" to "\"status\":\"fine\"",
            "\"hasPace\":true" to "\"hasPace\":\"yes\"",
            "\"projectedAtReset\":91" to "\"projectedAtReset\":1000001",
            "\"fullAt\":\"2026-11-24T13:00:00Z\"" to "\"fullAt\":\"soon\"",
            "\"readAt\":\"2026-11-24T11:55:00Z\"" to "\"readAt\":\"2026-11-24T11:55:00+09:00\"",
            "\"source\":\"team-max\"}" to "\"source\":\"\"}",
            "\"sameAs\":[]}]}," to "\"sameAs\":{}}]},",
            "\"windows\":[]" to "\"windows\":null",
            "\"sevenDayThreshold\":80" to "\"sevenDayThreshold\":0",
            "\"sevenDayThreshold\":80" to "\"sevenDayThreshold\":101",
            "\"sevenDayThreshold\":80}" to "\"sevenDayThreshold\":80},{\"source\":\"max\",\"sevenDayThreshold\":70}",
            "\"thresholds\":[" to "\"limits\":[",
            "{\"funding\":{\"nodes\":[" to "{\"funding\":{\"nodes\":{\"list\":[")
        for ((from, to) in malformed) {
            assertEquals(from, 1, answer.windowed(from.length).count { it == from })
            val failure = runCatching { readBudgetFunding(answer.replace(from, to)) }.exceptionOrNull()
            assertEquals("$from -> $to", Failure.INVALID_RESPONSE, (failure as? NodeFailure)?.reason)
        }
    }

    @Test fun theAccessProbeReadsTheOverviewForItsShapeOnly() {
        val overview = answer.substringAfter("{\"funding\":").substringBefore(",\n      \"thresholds\"")
        readFundingAccess(overview)
        val failure = runCatching { readFundingAccess(overview.replace("\"isHome\":true", "\"isHome\":false")) }.exceptionOrNull()
        assertEquals(Failure.INVALID_RESPONSE, (failure as? NodeFailure)?.reason)
    }
}
