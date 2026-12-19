package agency.android.inbox.item.explanation.page

import java.security.MessageDigest
import java.util.Base64
import org.junit.Assert.*
import org.junit.Test

/** The libraries of a page as the home node gives them: what is checked of their bytes before they go into a page. */
class LibraryLoadTest {
    private fun ref(name: String, kind: LibraryKind = LibraryKind.SCRIPT, integrity: String? = null) =
        LibraryRef(LibraryAddress("https://unpkg.com/$name@1.0.0/a.${if (kind == LibraryKind.STYLE) "css" else "js"}", kind), integrity)
    private fun source(vararg answers: Pair<LibraryRef, ByteArray?>) = LibrarySource { url -> answers.first { it.first.address.url == url }.second }
    private fun hash(algorithm: String, bytes: ByteArray) = Base64.getEncoder().encodeToString(MessageDigest.getInstance(algorithm).digest(bytes))
    private fun load(vararg answers: Pair<LibraryRef, ByteArray?>) = loadLibraries(answers.map { it.first }, source(*answers))

    @Test fun aLibraryIsGivenAsItsAddressItsKindAndItsText() {
        val script = ref("a"); val style = ref("b", LibraryKind.STYLE)
        assertEquals(
            listOf(PageLibrary(script.address.url, "script", "var a = 1"), PageLibrary(style.address.url, "style", "p{color:red}")),
            load(script to "var a = 1".toByteArray(), style to "p{color:red}".toByteArray()),
        )
    }

    @Test fun aLibraryTheNodeDoesNotGiveOrCannotBeReadIsLeftOutAndTheRestStay() {
        val gone = ref("gone"); val broken = ref("broken"); val fine = ref("fine")
        val thrower = LibrarySource { url -> if (url == broken.address.url) error("no answer") else if (url == gone.address.url) null else "ok".toByteArray() }
        assertEquals(listOf("ok"), loadLibraries(listOf(gone, broken, fine), thrower).map { it.text })
    }

    @Test fun aFontIsNeverAskedFor() {
        val font = LibraryRef(LibraryAddress("https://cdnjs.cloudflare.com/ajax/libs/acme/1.0.0/a.woff2", LibraryKind.FONT), null)
        var asked = 0
        assertEquals(emptyList<PageLibrary>(), loadLibraries(listOf(font), LibrarySource { asked += 1; "x".toByteArray() }))
        assertEquals(0, asked)
    }

    @Test fun anEmptyOrTooLargeFileIsLeftOutAndOneOfTheBoundIsKept() {
        val empty = ref("empty"); val atBound = ref("at"); val over = ref("over")
        val result = load(empty to ByteArray(0), atBound to ByteArray(MOST_LIBRARY_BYTES) { 'a'.code.toByte() }, over to ByteArray(MOST_LIBRARY_BYTES + 1) { 'a'.code.toByte() })
        assertEquals(listOf(atBound.address.url), result.map { it.url })
        assertEquals(4 * 1024 * 1024, MOST_LIBRARY_BYTES)
    }

    @Test fun bytesThatAreNotUtf8AreLeftOut() {
        val broken = ref("broken"); val fine = ref("fine")
        assertEquals(listOf(fine.address.url), load(broken to byteArrayOf(0x61, 0xC3.toByte(), 0x28), fine to "café 😀".toByteArray()).map { it.url })
        assertEquals("café 😀", load(fine to "café 😀".toByteArray()).single().text)
        assertEquals(emptyList<PageLibrary>(), load(broken to byteArrayOf(0xFF.toByte())))
    }

    @Test fun aFileThatCouldEndItsElementEarlyIsLeftOut() {
        for (text in listOf("a</script>b", "a</SCRIPT >b", "a</style>b", "a</Style", "a<!--b", "var s = '<!-' + '-'; </script")) {
            assertEquals(text, emptyList<PageLibrary>(), load(ref("x") to text.toByteArray()))
        }
        assertEquals(1, load(ref("x") to "a < /script> <b> <!- c".toByteArray()).size)
    }

    @Test fun theIntegrityThePageWroteIsCheckedAgainstTheBytes() {
        val bytes = "var a = 1".toByteArray()
        for (algorithm in listOf("SHA-256" to "sha256", "SHA-384" to "sha384", "SHA-512" to "sha512")) {
            val good = "${algorithm.second}-${hash(algorithm.first, bytes)}"
            assertEquals(algorithm.second, 1, load(ref("x", integrity = good) to bytes).size)
            assertEquals(algorithm.second, 1, load(ref("x", integrity = good.uppercase().replace(hash(algorithm.first, bytes).uppercase(), hash(algorithm.first, bytes))) to bytes).size)
            assertEquals(algorithm.second, 0, load(ref("x", integrity = "${algorithm.second}-${hash(algorithm.first, "other".toByteArray())}") to bytes).size)
        }
        val good = "sha256-${hash("SHA-256", bytes)}"; val wrong = "sha256-${hash("SHA-256", "no".toByteArray())}"
        assertEquals("any one of several hashes", 1, load(ref("x", integrity = "$wrong $good") to bytes).size)
        assertEquals("the options after a ? are not part of the hash", 1, load(ref("x", integrity = "$good?ct=application/javascript") to bytes).size)
        assertEquals("none of several", 0, load(ref("x", integrity = "$wrong sha512-${hash("SHA-512", "no".toByteArray())}") to bytes).size)
    }

    @Test fun anIntegrityWithNoHashThisAppKnowsChecksNothingAsABrowserDoes() {
        val bytes = "var a = 1".toByteArray()
        for (integrity in listOf(null, "", "  ", "md5-AAAA", "sha1-AAAA", "nodash", "-AAAA")) assertEquals(integrity, 1, load(ref("x", integrity = integrity) to bytes).size)
        assertEquals("a known hash that is wrong still fails beside an unknown one", 0, load(ref("x", integrity = "md5-AAAA sha256-AAAA") to bytes).size)
    }

    @Test fun theLibrariesAreHeldTogetherToTheTotalAndEveryOneAfterTheFirstThatPassesItIsLeftOut() {
        val chunk = ByteArray(MOST_LIBRARY_BYTES) { 'a'.code.toByte() }
        val small = ByteArray(10) { 'b'.code.toByte() }
        val refs = listOf(ref("one"), ref("two"), ref("three"), ref("four"))
        val result = loadLibraries(refs, LibrarySource { url -> if (url == refs[2].address.url) chunk.copyOf(1) else if (url == refs[3].address.url) small else chunk })
        assertEquals(listOf(refs[0].address.url, refs[1].address.url), result.map { it.url })
        assertEquals(8 * 1024 * 1024, MOST_LIBRARIES_BYTES)
        val exact = loadLibraries(refs.take(2), LibrarySource { chunk })
        assertEquals(2, exact.size)
    }

    @Test fun noLibraryAfterTheFirstThatPassesTheTotalIsAskedFor() {
        val chunk = ByteArray(MOST_LIBRARY_BYTES) { 'a'.code.toByte() }
        val refs = listOf(ref("one"), ref("two"), ref("three"), ref("four"))
        val asked = mutableListOf<String>()
        val source = LibrarySource { url -> asked += url; chunk }
        assertEquals(2, loadLibraries(refs, source).size)
        assertEquals("loadLibraries", refs.take(3).map { it.address.url }, asked)
        asked.clear()
        val executor = java.util.concurrent.Executors.newSingleThreadExecutor()
        try {
            assertEquals(2, loadLibrariesWithin(refs, source, executor).size)
        } finally {
            executor.shutdownNow()
        }
        assertEquals("loadLibrariesWithin", refs.take(3).map { it.address.url }, asked)
    }

    @Test fun theTotalIsCountedInBytesOfTheTextAndNotInCharacters() {
        val wide = "é".repeat(MOST_LIBRARY_BYTES / 2).toByteArray()
        assertEquals(MOST_LIBRARY_BYTES, wide.size)
        val refs = listOf(ref("one"), ref("two"), ref("three"))
        assertEquals(2, loadLibraries(refs, LibrarySource { wide }).size)
    }

    /** The web reads a file with `TextDecoder('utf-8', { fatal: true })`, which drops a leading byte order mark; the same bytes give the same text here, and the total counts that text. */
    @Test fun aLeadingByteOrderMarkIsDroppedAsTheWebDoes() {
        val script = ref("bom")
        val mark = byteArrayOf(0xEF.toByte(), 0xBB.toByte(), 0xBF.toByte())
        assertEquals(listOf("var a = 1"), load(script to mark + "var a = 1".toByteArray()).map { it.text })
        assertEquals("only the first one", "\uFEFFa", load(script to mark + mark + "a".toByteArray()).single().text)
        assertEquals("one that is not first is text", "a\uFEFFb", load(script to "a".toByteArray() + mark + "b".toByteArray()).single().text)
        val full = ByteArray(MOST_LIBRARY_BYTES - 3) { 'a'.code.toByte() }
        assertEquals("a file of the limit that starts with the mark is read", 1, load(script to mark + full).size)
        val refs = listOf(ref("one"), ref("two"), ref("three"))
        val files = listOf(ByteArray(MOST_LIBRARY_BYTES) { 'a'.code.toByte() }, mark + ByteArray(MOST_LIBRARY_BYTES - 3) { 'b'.code.toByte() }, "c".toByteArray())
        assertEquals("the total counts the text without the mark", 3, loadLibraries(refs, LibrarySource { url -> files[refs.indexOfFirst { it.address.url == url }] }).size)
    }
}
