package agency.android.inbox.item.explanation

import org.junit.Assert.*
import org.junit.Test

class RichTextTest {
    @Test fun onlyHttpAndHttpsBecomeLinksAndDifferingMarkdownShowsHost() {
        val text = explanationText("https://agency.dev/a javascript:evil file:///tmp/x [read](https://docs.dev/p)")
        assertEquals(1, text.getStringAnnotations("explanation-url", 0, text.length).size)
        assertTrue(text.text.contains("javascript:evil"))
        assertTrue(text.text.contains("file:///tmp/x"))
        assertTrue(text.text.contains("[read](https://docs.dev/p)"))
    }

    @Test fun markdownLinksRemainWrittenText() {
        val text = explanationText("[https://agency.dev/help](https://agency.dev/help)")
        assertEquals("[https://agency.dev/help](https://agency.dev/help)", text.text)
        assertEquals(0, text.getStringAnnotations("explanation-url", 0, text.length).size)
    }

    @Test fun markdownLabelsThatLookLikeAddressesRemainWrittenText() {
        val text = explanationText("[https://shown.example/help](https://target.example/help)")
        assertEquals("[https://shown.example/help](https://target.example/help)", text.text)
        assertEquals(0, text.getStringAnnotations("explanation-url", 0, text.length).size)
    }

    @Test fun unsupportedMarkdownTargetRemainsLiteral() {
        val text = explanationText("[run](javascript:alert(1)) [read](file:///tmp/a)")
        assertEquals(0, text.getStringAnnotations("explanation-url", 0, text.length).size)
        assertEquals("[run](javascript:alert(1)) [read](file:///tmp/a)", text.text)
    }

    @Test fun onlyPublicPlainHostsBecomeLinks() {
        val text = explanationText(
                "https://agency.dev http://agency.dev/path " +
                "https://localhost https://intranet https://example.local https://127.0.0.1:4700 " +
                "https://пример.example"
        )
        val links = text.getStringAnnotations("explanation-url", 0, text.length)
        assertEquals(listOf("https://agency.dev", "http://agency.dev/path"), links.map { it.item })
    }

    @Test fun hostOnlyMatchFollowedByAnyScriptLetterOrDigitIsNotLinked() {
        val text = explanationText("https://agency.devа http://agency.dev１")
        assertEquals(0, text.getStringAnnotations("explanation-url", 0, text.length).size)
    }

    @Test fun hostOnlyMatchRequiresAnAsciiPunctuationOrWhitespaceBoundary() {
        val lookalikes = (0..0xFFFF).asSequence()
            .filter { java.lang.Character.getType(it) in setOf<Int>(24, 20, 6, 8, 16) }
            .map { it.toChar() }
            .filter { !it.isWhitespace() && it !in "/.,;:!?')]}" }
            .take(64)
            .toList()
        lookalikes.forEach { character ->
            val text = explanationText("https://agency.dev$character")
            if (text.getStringAnnotations("explanation-url", 0, text.length).isNotEmpty()) fail("U+%04X".format(character.code))
        }
    }

    @Test fun zeroWidthNoBreakSpaceIsNotAHostBoundary() {
        val text = explanationText("https://agency.dev\uFEFF")
        assertEquals(0, text.getStringAnnotations("explanation-url", 0, text.length).size)
    }
}
