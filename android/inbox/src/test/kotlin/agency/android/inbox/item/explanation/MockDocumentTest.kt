package agency.android.inbox.item.explanation

import org.jsoup.Jsoup
import org.junit.Assert.*
import org.junit.Test

class MockDocumentTest {
    @Test fun svgAnimationCannotRestoreAnAddressWithoutScripts() {
        for (tag in listOf("animate", "animateMotion", "animateTransform", "set", "discard")) {
            val output = mockDocument("""<svg><a><$tag attributeName="href"
                to="https://example.test" values="https://example.test" begin="0s" fill="freeze"/>
                <text>Open</text></a><rect width="10" height="10"/></svg>""")
            val parsed = Jsoup.parse(output)
            assertTrue("Animation must be removed: $tag", parsed.select(tag).isEmpty())
            assertEquals("Open", parsed.select("svg text").text())
            assertEquals(1, parsed.select("svg rect").size)
        }
    }

    @Test fun namespaceEdgesRemainStableAfterAnotherParse() {
        for (html in listOf(
            "<svg><foreignObject><math><mtext><a href='https://example.test'>Link</a></mtext></math></foreignObject></svg>",
            "<math><mtext><table><mglyph><style><!--</style><img title='--><a href=https://example.test>Open</a>'>",
            "<noscript><p title='</noscript><a href=https://example.test>Open</a>'>Words")) {
            val output = mockDocument(html)
            assertEquals(output, mockDocument(output))
            assertTrue(Jsoup.parse(output).select("[href], [action], [formaction], [ping]").isEmpty())
        }
    }

    @Test fun aParserThatNeverSettlesStopsAfterThreePasses() {
        var passes = 0
        assertThrows(IllegalArgumentException::class.java) {
            mockDocument("<plaintext>A design") { input ->
                passes++
                Jsoup.parse(input).outerHtml()
            }
        }
        assertEquals(3, passes)
    }

    @Test fun markupThatKeepsChangingIsRefusedInsteadOfLoaded() {
        assertThrows(IllegalArgumentException::class.java) { mockDocument("<plaintext>A design") }
    }

    @Test fun navigationMarkupCannotBecomeALookupOrASubmission() {
        val output = mockDocument("""</head><html><head>
            <META HTTP-EQUIV="refresh" content="0;url=https://example.test/refresh">
            <link rel="dns-prefetch" href="//example.test"><link rel="preconnect" href="https://example.test">
            <base href="https://example.test"></head><body>
            <a HREF="https://example.test" ping="https://example.test/ping">Read</a>
            <svg><a xlink:href="https://example.test"><text>Vector</text></a></svg>
            <button formaction="https://example.test">Send</button>
            <form action="https://example.test"><input></form>
            <iframe srcdoc="bad"></iframe><frame src="bad"><object data="bad"></object><embed src="bad">
            <script>bad()</script></body></html>""")
        val parsed = Jsoup.parse(output)
        assertTrue(parsed.select("link, base, iframe, frame, object, embed, form, script").isEmpty())
        assertTrue(parsed.select("[href], [action], [formaction], [ping]").isEmpty())
        assertTrue(parsed.allElements.none { it.hasAttr("xlink:href") })
        assertEquals(listOf("Content-Security-Policy", "x-dns-prefetch-control"),
            parsed.select("meta[http-equiv]").map { it.attr("http-equiv") })
        assertEquals("off", parsed.select("meta[http-equiv=x-dns-prefetch-control]").attr("content"))
        assertTrue(parsed.text().contains("Read")); assertTrue(parsed.text().contains("Vector"))
    }

    @Test fun policyPrecedesAuthorMarkupAndStaticDesignContentSurvives() {
        val html = """<!doctype html><html><head><style>p{color:red}</style></head><body>
            <p style="padding:4px">A design</p><img src="data:image/png;base64,AA==">
            <svg viewBox="0 0 10 10"><rect width="10" height="10" fill="red"/></svg></body></html>"""
        val output = mockDocument(html)
        assertTrue(output.startsWith("<!doctype html><html><head><meta http-equiv=\"Content-Security-Policy\""))
        val doc = Jsoup.parse(output)
        val policy = doc.head().children().first()!!
        assertEquals("meta", policy.tagName())
        assertEquals("default-src 'none'; style-src 'unsafe-inline'; img-src data:; font-src data:; form-action 'none'; base-uri 'none'", policy.attr("content"))
        assertEquals("p{color:red}", doc.select("style").html())
        assertEquals("padding:4px", doc.select("p").attr("style"))
        assertTrue(doc.select("img").attr("src").startsWith("data:"))
        assertEquals(1, doc.select("svg rect").size)
    }
}
