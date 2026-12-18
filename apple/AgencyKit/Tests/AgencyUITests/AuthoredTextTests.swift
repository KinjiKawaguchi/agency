#if canImport(SwiftUI) && canImport(AppKit)
import AppKit
@testable import AgencyUI
import Foundation
import Testing

@Suite("Authored text, with the platform's Markdown parser and pasteboard")
@MainActor
struct AuthoredTextTests {
    private func links(_ attributed: AttributedString) -> [String] { attributed.runs.compactMap { $0.link?.absoluteString } }

    @Test("a Markdown link whose words look like another address shows its real host, and one to another scheme is no link")
    func markdownLinks() {
        let spoof = InlineMarkdown.attributed("[https://bank.example/login](https://evil.test/x)")
        #expect(String(spoof.characters) == "https://bank.example/login (evil.test)")
        #expect(links(spoof) == ["https://evil.test/x"])
        let script = InlineMarkdown.attributed("[go](javascript:alert(1)) and [app](myapp://open) and https://example.com/ok")
        #expect(links(script) == ["https://example.com/ok"])
    }

    @Test("a code span is left alone, and bold stays on the words of a link")
    func marks() {
        #expect(links(InlineMarkdown.attributed("run `curl https://example.com/a`")).isEmpty)
        let bold = InlineMarkdown.attributed("**[docs](https://example.com/)**")
        let run = bold.runs.first
        #expect(run?.inlinePresentationIntent == .stronglyEmphasized && run?.link != nil)
    }

    @Test("inline code in a reply is marked as code, and inline HTML stays its characters")
    func codeAndHTML() {
        let code = InlineMarkdown.attributed("run `make test` now")
        let marked = code.runs.filter { $0.inlinePresentationIntent?.contains(.code) == true }.map { String(code[$0.range].characters) }
        #expect(marked == ["make test"])
        #expect(String(code.characters) == "run make test now")
        let html = InlineMarkdown.attributed("<b>bold</b> <script>alert(1)</script>")
        #expect(String(html.characters) == "<b>bold</b> <script>alert(1)</script>")
        #expect(links(html).isEmpty)
    }

    @Test("copying a message puts its exact words on the pasteboard, and nothing else")
    func copy() {
        let board = NSPasteboard(name: NSPasteboard.Name("agency.test.\(UUID().uuidString)"))
        board.clearContents()
        board.setString("old", forType: .string)
        let words = "  See https://example.com/a?b=c\n\n  [go](javascript:x)  "
        Pasteboard.copy(words, to: board)
        #expect(board.string(forType: .string) == words)
        #expect(board.pasteboardItems?.count == 1)
    }
}
#endif
