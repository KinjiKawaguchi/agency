import Foundation
import Testing

/// The inbox says "of N in all" only when every team has been read. The decision is in the model (`InboxList.appliedLine`); what the screen has to do is give it the desk's own
/// answer, and nothing in between may say the total again. The sources are read, as `TicketsScreenGuardTests` does, because the screens are compiled only where SwiftUI is.
@Suite("The inbox's total is said only when every team was read")
struct InboxTotalGuardTests {
    private static func code(_ relative: String, from file: String = #filePath) throws -> String {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<3 { url.deleteLastPathComponent() }
        return TicketsScreenGuardTests.code(try String(contentsOf: url.appendingPathComponent(relative), encoding: .utf8))
    }

    private static let lines: [(file: String, code: String, why: String)] = [
        ("Sources/AgencyUI/Desk/DeskScreen.swift", "isTotalKnown: store.teamFailures.isEmpty", "the desk's own list of teams it could not read decides whether the total is known"),
        ("Sources/AgencyUI/Inbox/InboxPile.swift", "line: list.appliedLine(isTotalKnown: isTotalKnown)", "the band says what the list says, with what the desk knows"),
        ("Sources/AgencyUI/Inbox/InboxFilters.swift", "Text(line)", "the band draws the line as it is given"),
    ]

    private static let forbidden: [(file: String, code: String)] = [
        ("Sources/AgencyUI/Inbox/InboxFilters.swift", "Ja.Inbox.matches"),
        ("Sources/AgencyUI/Inbox/InboxPile.swift", "Ja.Inbox.matches"),
        ("Sources/AgencyUI/Desk/DeskScreen.swift", "Ja.Inbox.matches"),
    ]

    @Test("the desk gives the pile whether every team was read, and the band draws what the list says")
    func wired() throws {
        for line in Self.lines {
            #expect(try Self.code(line.file).contains(line.code), Comment(rawValue: "\(line.file): \(line.code) (\(line.why))"))
        }
    }

    @Test("no screen words the total itself")
    func noScreenSaysTheTotal() throws {
        for line in Self.forbidden {
            #expect(!(try Self.code(line.file).contains(line.code)), Comment(rawValue: "\(line.file) says the total itself: \(line.code)"))
        }
    }
}
