import Foundation
import Testing

/// The rule for a note over the limit is tested in `AgencyModel` (`CommentLimit`, `ReplyControls`). The line that draws it next to the box is SwiftUI that no
/// test here compiles: without it a note over the limit has buttons that do nothing and no word of why, and nothing else fails. So the source is read, as
/// `ChartFocusGuardTests` does.
@Suite("The box to decide says why a note is too long")
struct CommentLimitWiringGuardTests {
    private static let line = "if controls.overLimit > 0 { Text(Ja.InboxItem.commentOverLimit(controls.overLimit))"

    private static func box() throws -> String {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        let source = try String(contentsOf: url.appendingPathComponent("AgencyKit/Sources/AgencyUI/Desk/DecideBox.swift"), encoding: .utf8)
        return TicketsScreenGuardTests.code(source)
    }

    @Test("the box draws how far over the note is, from the controls' count")
    func drawn() throws {
        #expect(try Self.box().contains(Self.line))
    }

    @Test("a line in a comment is not the line")
    func commentIsNotTheLine() {
        #expect(!TicketsScreenGuardTests.code("// \(Self.line)").contains(Self.line))
    }
}
