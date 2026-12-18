import Foundation
import Testing

/// The agent search of the talk list opens with the keyboard and is a round field of 44 points (agency#4700): one tap on the search icon focuses the field it opens, and a press anywhere in
/// the capsule focuses it too. The views are SwiftUI, which no test here compiles, so the source is read, as `UnitTreeGuardTests` does.
@Suite("The agent search opens focused, in a round field")
struct AgentSearchFocusGuardTests {
    private static func code(_ file: String) throws -> String {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        let text = try String(contentsOf: url.appendingPathComponent("AgencyKit/Sources/AgencyUI/\(file)"), encoding: .utf8)
        return TicketsScreenGuardTests.code(text).split(whereSeparator: \.isWhitespace).joined(separator: " ")
    }

    static let required: [(file: String, code: String, why: String)] = [
        ("Talk/TalkListHead.swift", "IconButton(name: .search) { isSearching.toggle() isSearchFocused = isSearching }", "one tap on the search icon opens the field with the keyboard"),
        ("Talk/TalkListHead.swift", ".focused($isSearchFocused)", "the field is the one that has the focus"),
        ("Talk/TalkListHead.swift", ".submitLabel(.search)", "the keyboard's key says search"),
        ("Talk/TalkListHead.swift", ".roundField(focused: $isSearchFocused, minHeight: 44)", "the field is a capsule of 44 points that a press anywhere in focuses"),
        ("RoundControls.swift", ".padding(.vertical, 10) .frame(minHeight: minHeight) .background(Theme.card, in: Theme.controlCorner)", "a field that says its least height is that high, capsule included"),
    ]

    @Test("each of them is in the source")
    func inTheSource() throws {
        var missing: [String] = []
        for item in Self.required where !(try Self.code(item.file)).contains(item.code) { missing.append("\(item.file): \(item.why)") }
        #expect(missing.isEmpty, Comment(rawValue: missing.joined(separator: "\n")))
    }

    @Test("the search field has no fixed 36 point height and no plain style of its own")
    func noOwnShape() throws {
        let code = try Self.code("Talk/TalkListHead.swift")
        for forbidden in ["minHeight: 36", ".textFieldStyle(.plain) .autocorrectionDisabled()"] {
            #expect(!code.contains(forbidden), "TalkListHead.swift has \(forbidden)")
        }
    }
}
