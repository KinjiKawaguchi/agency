package agency.android.inbox.item.explanation.page

import org.junit.Assert.*
import org.junit.Test

/** The libraries a page names, as the app asks for them: the web client's cases, so that both ask for the libraries the relay can put in. */
class LibraryRefsTest {
    private val script = "https://cdn.jsdelivr.net/npm/acme-counter@1.2.3/dist/counter.min.js"
    private val other = "https://unpkg.com/acme-other@2.0.0/dist/other.js"
    private val style = "https://unpkg.com/acme-style@1.0.0/dist/style.css"
    private val cdnjs = "https://cdnjs.cloudflare.com/ajax/libs/acme/1.0.0/acme.min.css"
    private fun urls(html: String) = libraryRefsOf(html).map { it.address.url }

    @Test fun aScriptAndAStyleAreAskedForInTheOrderThePageNamesThemWithTheIntegrityItWrote() {
        val refs = libraryRefsOf("""<link rel="stylesheet" href="$style"><script src="$script" integrity=" sha384-AAAA "></script><script src="$other"></script>""")
        assertEquals(listOf(
            LibraryRef(LibraryAddress(style, LibraryKind.STYLE), null),
            LibraryRef(LibraryAddress(script, LibraryKind.SCRIPT), "sha384-AAAA"),
            LibraryRef(LibraryAddress(other, LibraryKind.SCRIPT), null),
        ), refs)
    }

    @Test fun aModuleScriptAndAScriptOfATypeThatIsCodeAreAskedFor() {
        assertEquals(listOf(script), urls("""<script type="module" src="$script"></script>"""))
        assertEquals(listOf(script), urls("""<script type=" Text/JavaScript " src="$script"></script>"""))
        assertEquals(listOf(script), urls("""<script type="" src="$script"></script>"""))
        assertEquals(listOf(other), urls("""<script type="application/javascript" src="$other"></script>"""))
    }

    @Test fun aScriptOfATypeThatIsDataNamesNoLibrary() {
        assertEquals(emptyList<String>(), urls("""<script type="importmap" src="$script"></script><script type="text/plain" src="$other"></script>"""))
    }

    @Test fun aLinkIsAskedForOnlyWhenItsRelIsStylesheetAndNothingElse() {
        assertEquals(listOf(style), urls("""<link REL="StyleSheet" href="  $style  ">"""))
        assertEquals(listOf(style), urls("""<link rel=" stylesheet " href="$style">"""))
        assertEquals(emptyList<String>(), urls("""<link rel="stylesheet preload" href="$style"><link rel="alternate stylesheet" href="$cdnjs">"""))
        assertEquals(emptyList<String>(), urls("""<link rel="preload" href="$style"><link rel="prefetch" href="$other"><link rel="icon" href="$script"><link href="$style">"""))
    }

    @Test fun aLibraryOfTheWrongKindForItsElementIsNotAskedFor() {
        assertEquals(emptyList<String>(), urls("""<script src="$style"></script><link rel="stylesheet" href="$script">"""))
        assertEquals(emptyList<String>(), urls("""<link rel="stylesheet" href="https://cdnjs.cloudflare.com/ajax/libs/acme/1.0.0/a.woff2">"""))
    }

    @Test fun anAddressOffTheListIsNotAskedForAmongTwoThatAre() {
        assertEquals(listOf(script, style), urls("""<script src="https://evil.test/a.js"></script><script src="$script"></script><script src="$other?x=1"></script><link rel="stylesheet" href="$style">"""))
    }

    @Test fun theSameLibraryTwiceIsAskedForOnce() {
        assertEquals(listOf(script), urls("""<script src="$script"></script><script src="$script"></script>"""))
        assertEquals(listOf(script), urls("""<script src="$script" integrity="sha256-A"></script><script src=" $script "></script>"""))
    }

    @Test fun aLibraryInATemplateIsNotAskedForAndOneInTheBodyIs() {
        assertEquals(listOf(script), urls("""<body><template><script src="$other"></script></template><script src="$script"></script></body>"""))
    }

    @Test fun aPageThatNamesNoLibraryAsksForNone() {
        assertEquals(emptyList<String>(), urls("<p>hello</p><script>var a = 1</script>"))
        assertEquals(emptyList<String>(), urls(""))
    }

    @Test fun noMoreThanTheBoundAreAskedForAndTheFirstOnes() {
        val many = (0 until MOST_LIBRARIES + 3).joinToString("") { """<script src="https://unpkg.com/acme$it@1.0.0/a.js"></script>""" }
        val refs = urls(many)
        assertEquals(MOST_LIBRARIES, refs.size)
        assertEquals("https://unpkg.com/acme0@1.0.0/a.js", refs.first())
        assertEquals("https://unpkg.com/acme7@1.0.0/a.js", refs.last())
    }

    @Test fun aScriptWithNoAddressOrAnEmptyIntegrityIsHandled() {
        assertEquals(listOf(null), libraryRefsOf("""<script src="$script" integrity="  "></script>""").map { it.integrity })
        assertEquals(emptyList<String>(), urls("""<script></script><script src=""></script>"""))
    }
}
