import Foundation
import Testing

/// A pressed row of the talk list is filled at once (agency#4699): the list's buttons use a style that fills the row with the selected row's fill while it is pressed. The views are
/// SwiftUI, which no test here compiles, so the source is read, as `UnitTreeGuardTests` does.
@Suite("A pressed row of the talk list is filled")
struct PressedRowGuardTests {
    private static func code(_ file: String) throws -> String {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        let text = try String(contentsOf: url.appendingPathComponent("AgencyKit/Sources/AgencyUI/Talk/\(file)"), encoding: .utf8)
        return TicketsScreenGuardTests.code(text).split(whereSeparator: \.isWhitespace).joined(separator: " ")
    }

    @Test("the list's rows use the style, and the style fills a pressed row with the selected fill and nothing else")
    func rowsAreFilledWhilePressed() throws {
        let page = try Self.code("TalkPage.swift")
        #expect(page.contains("TalkRow(agent: agent, words: TalkRowWords(of: agent, now: now), isOpen: TalkTarget(agent) == openTarget) } .buttonStyle(PressedRowStyle())"), "the rows of the list are pressed with the style")
        let style = try Self.code("PressedRowStyle.swift")
        #expect(style.contains("configuration.label .background(configuration.isPressed ? Theme.selectedFill : Color.clear)"), "a pressed row is filled with the selected row's fill, an unpressed one is not")
    }
}
