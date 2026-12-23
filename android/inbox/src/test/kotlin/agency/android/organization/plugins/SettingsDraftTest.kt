package agency.android.organization.plugins

import agency.android.client.organization.plugins.AttachInput
import agency.android.client.organization.plugins.HeldAttachment
import agency.android.client.organization.plugins.PluginLimit
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import org.junit.Assert.assertEquals
import org.junit.Test

class SettingsDraftTest {
    private val settings = buildJsonObject { put("window", 7) }
    private fun held(every: Long = 3600, onBroken: List<String> = listOf("mark")) = HeldAttachment(every, onBroken, listOf(PluginLimit("alerts", "0")), settings)

    @Test fun theIntervalsAreOneHourAndOneDayAndTheCurrentOneBesidesWhenItIsNeither() {
        assertEquals(listOf(3_600L, 86_400L), SettingsDraft(held(3600)).intervals)
        assertEquals(listOf(3_600L, 86_400L), SettingsDraft(held(86_400)).intervals)
        assertEquals(listOf(900L, 3_600L, 86_400L), SettingsDraft(held(900)).intervals)
        assertEquals(listOf(3_600L, 7_200L, 86_400L), SettingsDraft(held(7_200)).intervals)
        assertEquals(listOf(3_600L, 86_400L, 90_000L), SettingsDraft(held(90_000)).intervals)
    }

    @Test fun theDraftStartsOnWhatTheAttachmentHolds() {
        assertEquals(3600L to true, SettingsDraft(held()).let { it.everySeconds to it.marks })
        assertEquals(7200L to false, SettingsDraft(held(7200, listOf("notify"))).let { it.everySeconds to it.marks })
    }

    @Test fun theMarkIsPutFirstAndTheWordsThisAppDoesNotKnowAreKept() {
        assertEquals(AttachInput(86_400, listOf("mark", "notify", "request"), held().limits, settings), SettingsDraft(held(onBroken = listOf("notify", "request", "mark")), 86_400, true).input())
        assertEquals(listOf("notify", "request"), SettingsDraft(held(onBroken = listOf("notify", "mark", "request")), 3600, false).input().onBroken)
        assertEquals(listOf("mark"), SettingsDraft(held(onBroken = emptyList()), 3600, true).input().onBroken)
        assertEquals(emptyList<String>(), SettingsDraft(held(onBroken = emptyList()), 3600, false).input().onBroken)
    }

    @Test fun aNoticeAndARequestAreSetAndTakenOffAsTheMarkIsAndAWordThisAppDoesNotKnowStays() {
        assertEquals(listOf("mark", "notify", "request"), SettingsDraft(held(), notifies = true, requests = true).input().onBroken)
        assertEquals(emptyList<String>(), SettingsDraft(held(onBroken = listOf("notify", "request")), notifies = false, requests = false).input().onBroken)
        assertEquals(listOf("mark", "later"), SettingsDraft(held(onBroken = listOf("later", "mark"))).input().onBroken)
    }

    @Test fun theLimitsChosenAreTheOnesSent() {
        val chosen = listOf(PluginLimit("alerts", "4"))
        assertEquals(chosen, SettingsDraft(held(), limits = chosen).input().limits)
    }

    @Test fun theLimitsAndTheSettingsAreSentAsTheyCame() {
        val input = SettingsDraft(held(), 86_400, false).input()
        assertEquals(held().limits, input.limits)
        assertEquals(settings, input.settings)
    }
}
