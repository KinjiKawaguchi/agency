package agency.android.inbox.item.explanation

import org.junit.Assert.*
import org.junit.Test

class RichTextTest {
    @Test fun onlyHttpAndHttpsBecomeLinksAndDifferingMarkdownShowsHost() {
        val text = explanationText("https://example.test/a javascript:evil file:///tmp/x [read](https://agency.test/p)")
        assertEquals(2, text.getStringAnnotations("explanation-url", 0, text.length).size)
        assertTrue(text.text.contains("javascript:evil"))
        assertTrue(text.text.contains("file:///tmp/x"))
        assertTrue(text.text.contains("read (agency.test)"))
    }

    @Test fun sameMarkdownTargetStaysSelectableWithoutAHostSuffix() {
        val text = explanationText("[https://example.test/help](https://example.test/help)")
        assertEquals("https://example.test/help", text.text)
        assertEquals("https://example.test/help", text.getStringAnnotations("explanation-url", 0, text.length).single().item)
    }

    @Test fun unsupportedMarkdownTargetRemainsLiteral() {
        val text = explanationText("[run](javascript:alert(1)) [read](file:///tmp/a)")
        assertEquals(0, text.getStringAnnotations("explanation-url", 0, text.length).size)
        assertEquals("[run](javascript:alert(1)) [read](file:///tmp/a)", text.text)
    }
}
