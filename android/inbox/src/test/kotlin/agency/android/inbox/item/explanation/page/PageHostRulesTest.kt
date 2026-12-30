package agency.android.inbox.item.explanation.page

import android.net.Uri
import java.io.File
import kotlin.random.Random
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** The rules of the page host that need no web view: the gate, the literal a page is given in, the words, and the relay's files. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class PageHostRulesTest {
    private val all = HostFeatures(hasDocumentStartScript = true, hasProxyOverride = true, hasWebMessageListener = true, hasRendererProcess = true)

    @Test fun aPageIsDrawnWithScriptsOnlyWhenEveryFeatureIsThereAndTheProxyAndRelayAreReady() {
        assertEquals(PageGate.Open, gateOf(all, isProxyApplied = true, isRelayReady = true))
    }

    @Test fun eachMissingFeatureClosesTheGateWithItsOwnReason() {
        assertEquals(PageGate.Closed(PageUnavailable.NO_DOCUMENT_START_SCRIPT), gateOf(all.copy(hasDocumentStartScript = false), true, true))
        assertEquals(PageGate.Closed(PageUnavailable.NO_PROXY_OVERRIDE), gateOf(all.copy(hasProxyOverride = false), true, true))
        assertEquals(PageGate.Closed(PageUnavailable.NO_WEB_MESSAGE_LISTENER), gateOf(all.copy(hasWebMessageListener = false), true, true))
        assertEquals(PageGate.Closed(PageUnavailable.NO_RENDERER_PROCESS), gateOf(all.copy(hasRendererProcess = false), true, true))
        assertEquals(PageGate.Closed(PageUnavailable.PROXY_NOT_APPLIED), gateOf(all, isProxyApplied = false, isRelayReady = true))
        assertEquals(PageGate.Closed(PageUnavailable.RELAY_NOT_READY), gateOf(all, isProxyApplied = true, isRelayReady = false))
    }

    @Test fun aLiteralIsAlwaysOneStringThatReadsBackAsTheTextWhateverTheTextIs() {
        val random = Random(4112)
        val parts = listOf("\"", "\\", "</script>", "<!--", "&", " ", " ", "\u0000", "\n", "\r", "'", "\${x}", "`", "😀", "\ud800", "\udc00", "日本語", "\u007f", "\u0080")
        repeat(2000) {
            val text = buildString { repeat(random.nextInt(0, 40)) { append(if (random.nextBoolean()) parts.random(random) else random.nextInt(0, 0x10000).toChar().toString()) } }
            val literal = scriptLiteral(text)
            assertTrue(literal.all { it.code in 0x20..0x7e })
            assertEquals(text, Json.parseToJsonElement(literal).jsonPrimitive.content)
        }
    }

    @Test fun theLineAndParagraphSeparatorsAreNeverWrittenRaw() {
        val literal = scriptLiteral("a b c")
        assertFalse(literal.contains(' ') || literal.contains(' '))
        assertEquals("\"a\\u2028b\\u2029c\"", literal)
    }

    @Test fun theScriptThatGivesTheRelayItsPageHasOnlyALiteralAsItsVariablePart() {
        val message = pageMessage(PageContent("<p>\"</script><script>bad()</script>", "words", listOf(PageLibrary("https://cdn.jsdelivr.net/npm/a@1.0.0/a.js", "script", "var a = 1;"))))
        val script = postToRelayScript(message)
        assertTrue(script.startsWith("window.postMessage(\"") && script.endsWith("\", '*')"))
        assertFalse(script.contains("</script>"))
        val sent = Json.parseToJsonElement(message).jsonObject
        assertEquals("page", sent.getValue("kind").jsonPrimitive.content)
        assertEquals("true", sent.getValue("scripts").jsonPrimitive.content)
    }

    @Test fun aWordCountsOnlyWithTheSecretOfItsRun() {
        val secret = "0123456789abcdef0123456789abcdef"
        assertEquals(PageWord.READY, readWord("$secret agency-page-ready", secret))
        assertEquals(PageWord.BEAT, readWord("$secret agency-page-beat", secret))
        assertNull(readWord("agency-page-ready", secret))
        assertNull(readWord("other agency-page-ready", secret))
        assertNull(readWord("$secret agency-page-probe-done", secret))
        assertNull(readWord("$secret  agency-page-ready", secret))
        assertNull(readWord("$secret agency-page-ready ", secret))
        assertNull(readWord("${secret}agency-page-ready", secret))
        assertNull(readWord("${secret}_agency-page-ready", secret))
        assertNull(readWord("$secret\tagency-page-ready", secret))
        assertNull(readWord("$secret ", secret))
        assertNull(readWord("", secret))
        assertNull(readWord("$secret agency-page-ready", ""))
        assertNull(readWord(" agency-page-ready", ""))
    }

    @Test fun aWordAboutThePageCountsOnlyWithTheSecretOfItsRunAndWithinItsLength() {
        val secret = "0123456789abcdef0123456789abcdef"
        assertEquals(PageNews(PageNewsWord.PLACES, "[]"), readNews("$secret agency-page-places []", secret))
        assertEquals(PageNews(PageNewsWord.RECOMMENDS, "ship"), readNews("$secret agency-page-recommends ship", secret))
        assertEquals(PageNews(PageNewsWord.RECOMMENDS, ""), readNews("$secret agency-page-recommends ", secret))
        val longest = "agency-page-places " + "x".repeat(MOST_NEWS_CHARACTERS - "agency-page-places ".length)
        assertEquals(PageNewsWord.PLACES, readNews("$secret $longest", secret)?.word)
        assertNull(readNews("$secret ${longest}x", secret))
        assertNull(readNews("agency-page-places []", secret))
        assertNull(readNews("other agency-page-places []", secret))
        assertNull(readNews("${secret}agency-page-places []", secret))
        assertNull(readNews("$secret  agency-page-places []", secret))
        assertNull(readNews("$secret agency-page-places", secret))
        assertNull(readNews("$secret agency-page-picked costs", secret))
        assertNull(readNews("$secret agency-page-recommends ship", ""))
        assertNull(readNews(" agency-page-recommends ship", ""))
        assertNull(readWord("$secret agency-page-places []", secret))
    }

    @Test fun theAdapterPassesOnTheWordsTheHostReadsAndNoOther() {
        val adapter = org.robolectric.RuntimeEnvironment.getApplication().assets.open("page-host/adapter.js").bufferedReader().use { it.readText() }
        val quoted = Regex("'(agency-page-[^']*)'").findAll(adapter).map { it.groupValues[1] }.toSet()
        assertEquals((PageWord.entries.map(PageWord::text) + PageNewsWord.entries.map(PageNewsWord::text)).toSet(), quoted)
        assertTrue(adapter.contains("var most = $MOST_NEWS_CHARACTERS\n"))
        val relay = File(System.getProperty("agency.fixtures"), "../web/public/frame/page.js").readText()
        PageNewsWord.entries.forEach { assertTrue(it.text, relay.contains("'${it.text}'")) }
    }

    @Test fun anUnsupportedSelectionIsDroppedEvenFromTheRelay() {
        val runMarker = "0123456789abcdef0123456789abcdef"
        val selected = """agency-page-selection {"placeId":"cost","text":"Cost per month","left":20,"bottom":60}"""
        assertNull(readWord("$runMarker $selected", runMarker))
        assertNull(readNews("$runMarker $selected", runMarker))
        assertEquals(PageNews(PageNewsWord.PLACES, "[]"), readNews("$runMarker agency-page-places []", runMarker))
    }

    @Test fun aMessageCountsOnlyFromTheMainFrameAtTheRelaysOrigin() {
        assertTrue(isFromRelay(Uri.parse(RELAY_ORIGIN), true, RELAY_ORIGIN))
        assertFalse(isFromRelay(Uri.parse(RELAY_ORIGIN), false, RELAY_ORIGIN))
        assertFalse(isFromRelay(Uri.parse("https://example.test"), true, RELAY_ORIGIN))
        assertFalse(isFromRelay(Uri.parse("null"), true, RELAY_ORIGIN))
        assertFalse(isFromRelay(Uri.parse("$RELAY_ORIGIN.evil.test"), true, RELAY_ORIGIN))
    }

    @Test fun theRelayTheAppServesIsTheWebsByteForByte() {
        val web = File(System.getProperty("agency.fixtures"), "../web/public/frame")
        val assets = org.robolectric.RuntimeEnvironment.getApplication().assets
        for (name in listOf("page.html", "page.js")) {
            assertTrue(web.resolve(name).readBytes().contentEquals(assets.open("frame/$name").readBytes()))
        }
    }
}
