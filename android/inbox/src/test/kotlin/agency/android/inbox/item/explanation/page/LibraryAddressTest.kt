package agency.android.inbox.item.explanation.page

import java.net.URI
import kotlin.random.Random
import org.junit.Assert.*
import org.junit.Test

/** The list of libraries a page may name is a list of whole strings, never of parsed addresses (the web client and the node hold the same one). */
class LibraryAddressTest {
    @Test fun anAddressOfAFormOfTheListIsTakenWithItsKind() {
        for ((url, kind) in listOf(
            "https://cdn.jsdelivr.net/npm/acme-counter@1.2.3/dist/counter.min.js" to LibraryKind.SCRIPT,
            "https://cdn.jsdelivr.net/npm/@acme/charts@2.0.0-beta.1/dist/charts.mjs" to LibraryKind.SCRIPT,
            "https://unpkg.com/acme-counter@1.2.3/dist/counter.css" to LibraryKind.STYLE,
            "https://cdnjs.cloudflare.com/ajax/libs/acme-style/3.4.5/acme.min.css" to LibraryKind.STYLE,
            "https://cdnjs.cloudflare.com/ajax/libs/acme/1.0.0/fonts/acme.woff2" to LibraryKind.FONT,
        )) assertEquals(url, LibraryAddress(url, kind), libraryAddressOf(url))
    }

    @Test fun theWhiteSpaceAroundAnAddressIsNotPartOfIt() {
        assertEquals("https://unpkg.com/acme@1.0.0/a.js", libraryAddressOf("  https://unpkg.com/acme@1.0.0/a.js\n")?.url)
        assertEquals("https://unpkg.com/acme@1.0.0/a.js", libraryAddressOf(" ﻿https://unpkg.com/acme@1.0.0/a.js　")?.url)
        assertNull("a unit separator is not space to a script", libraryAddressOf("\u001Chttps://unpkg.com/acme@1.0.0/a.js"))
    }

    @Test fun anAddressNearAFormButNotOfItIsNotTaken() {
        for ((name, url) in listOf(
            "a version range" to "https://cdn.jsdelivr.net/npm/acme@^1.2.3/a.js",
            "a tag" to "https://cdn.jsdelivr.net/npm/acme@latest/a.js",
            "no version" to "https://cdn.jsdelivr.net/npm/acme/a.js",
            "a short version" to "https://cdn.jsdelivr.net/npm/acme@1.2/a.js",
            "http" to "http://cdn.jsdelivr.net/npm/acme@1.2.3/a.js",
            "a protocol-relative address" to "//cdn.jsdelivr.net/npm/acme@1.2.3/a.js",
            "another host" to "https://cdn.example.test/npm/acme@1.2.3/a.js",
            "a host that only starts like one" to "https://cdn.jsdelivr.net.example.test/npm/acme@1.2.3/a.js",
            "a user in the host" to "https://cdn.jsdelivr.net@example.test/npm/acme@1.2.3/a.js",
            "a user before the host" to "https://user@cdn.jsdelivr.net/npm/acme@1.2.3/a.js",
            "a port" to "https://cdn.jsdelivr.net:8443/npm/acme@1.2.3/a.js",
            "an upper-case host" to "https://CDN.jsdelivr.net/npm/acme@1.2.3/a.js",
            "a query" to "https://cdn.jsdelivr.net/npm/acme@1.2.3/a.js?x=1",
            "a fragment" to "https://cdn.jsdelivr.net/npm/acme@1.2.3/a.js#x",
            "a parent segment" to "https://cdn.jsdelivr.net/npm/acme@1.2.3/../../other@1.0.0/a.js",
            "a dot segment" to "https://cdn.jsdelivr.net/npm/acme@1.2.3/./a.js",
            "a parent segment in the file path" to "https://unpkg.com/acme@1.0.0/../a.js",
            "a parent segment after a directory" to "https://unpkg.com/acme@1.0.0/dist/../a.js",
            "a parent segment on cdnjs" to "https://cdnjs.cloudflare.com/ajax/libs/acme/1.0.0/../a.js",
            "a name that is two dots on cdnjs" to "https://cdnjs.cloudflare.com/ajax/libs/../1.0.0/a.js",
            "an encoded dot" to "https://cdn.jsdelivr.net/npm/acme@1.2.3/%2e%2e/a.js",
            "a backslash" to "https://cdn.jsdelivr.net/npm/acme@1.2.3/a\\b.js",
            "an empty segment" to "https://cdn.jsdelivr.net/npm/acme@1.2.3//a.js",
            "a file that is not code" to "https://cdn.jsdelivr.net/npm/acme@1.2.3/a.html",
            "a file with no extension" to "https://cdn.jsdelivr.net/npm/acme@1.2.3/a",
            "a source map" to "https://cdn.jsdelivr.net/npm/acme@1.2.3/a.js.map",
            "an npm name that starts with a dot" to "https://cdn.jsdelivr.net/npm/.acme@1.2.3/a.js",
            "the combined-files endpoint" to "https://cdn.jsdelivr.net/combine/npm/acme@1.2.3/a.js,npm/other@1.0.0/b.js",
            "the GitHub form" to "https://cdn.jsdelivr.net/gh/acme/app@1.2.3/a.js",
            "a cdnjs name that is a dot" to "https://cdnjs.cloudflare.com/ajax/libs/./1.0.0/a.js",
            "a data address" to "data:text/javascript,alert(1)",
            "a script address" to "javascript:alert(1)",
            "nothing" to "",
        )) assertNull(name, libraryAddressOf(url))
    }

    @Test fun anAddressIsTakenUpToTheBoundAndNotBeyondIt() {
        val prefix = "https://unpkg.com/acme@1.0.0/"
        fun ofLength(length: Int) = prefix + "a".repeat(length - prefix.length - ".js".length) + ".js"
        assertEquals(300, MOST_ADDRESS_CHARACTERS)
        assertEquals(ofLength(300), libraryAddressOf(ofLength(300))?.url)
        assertNull(libraryAddressOf(ofLength(301)))
    }

    @Test fun aLineBreakOrControlCharacterInsideAnAddressIsNotTaken() {
        for (bad in listOf("\n", "\r", "\t", "\u0000", " ", " ")) {
            assertNull(bad.codePointAt(0).toString(), libraryAddressOf("https://unpkg.com/acme@1.0.0/a${bad}b.js"))
            assertNull(bad.codePointAt(0).toString(), libraryAddressOf("https://unpkg${bad}.com/acme@1.0.0/a.js"))
        }
        assertNull("a line break at the end of the file", libraryAddressOf("https://unpkg.com/acme@1.0.0/a.js\nb"))
    }

    // For any string at all, what is taken is exactly what a parser would read the same way: https, one of the three hosts, no port, user, query or fragment, and a path that is the rest.
    @Test fun forAnyStringWhatIsTakenIsTheSameAfterAParserHasReadIt() {
        val pieces = listOf("https://", "http://", "//", "cdn.jsdelivr.net", "unpkg.com", "cdnjs.cloudflare.com", "/npm/", "/ajax/libs/", "acme", "@", "@1.2.3", "@1.2.3-rc.1", "/", "/", "..", ".", "%2e", "%2F",
            "a.js", "a.css", "a.woff2", "a.map", ":8443", "?q", "#f", "\\", "\n", " ", "x@")
        val valid = listOf("https://cdn.jsdelivr.net/npm/acme-counter@1.2.3/dist/counter.min.js", "https://unpkg.com/@acme/charts@2.0.0/a.css", "https://cdnjs.cloudflare.com/ajax/libs/acme/1.0.0/a.js")
        val random = Random(4112)
        var taken = 0
        repeat(40_000) { round ->
            val text = when (round % 3) {
                0 -> List(random.nextInt(1, 15)) { pieces.random(random) }.joinToString("")
                1 -> valid.random(random).let { base -> val at = random.nextInt(base.length + 1); base.take(at) + pieces.random(random) + base.drop(at) }
                else -> String(CharArray(random.nextInt(0, 60)) { random.nextInt(32, 127).toChar() })
            }
            val address = libraryAddressOf(text) ?: return@repeat
            taken += 1
            val uri = URI(address.url)
            assertEquals(text, "https", uri.scheme)
            assertTrue(text, uri.host in setOf("cdn.jsdelivr.net", "unpkg.com", "cdnjs.cloudflare.com"))
            assertEquals(text, -1, uri.port)
            assertNull(text, uri.rawUserInfo); assertNull(text, uri.rawQuery); assertNull(text, uri.rawFragment)
            assertEquals(text, address.url.substringAfter(uri.host), uri.rawPath)
            assertTrue(text, ".." !in address.url && "%" !in address.url && "\\" !in address.url)
        }
        assertTrue("the generator reaches the list: $taken", taken > 1_000)
    }
}
