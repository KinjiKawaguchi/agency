import Foundation
import Testing

/// A tapped notification reaches the request through the router, the shell's `takeLink`, and the desk screen. The chain's decisions are in the model and tested there
/// (`DeskStoreTests+TappedRequest`, `InboxLayoutTests`); what these lines hold is that the screens give the model what it decides with. The sources are read because the
/// screens are compiled only where SwiftUI is.
@Suite("A tapped notification reaches the request")
struct NotificationTapGuardTests {
    private static func code(_ relative: String, from file: String = #filePath) throws -> String {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<3 { url.deleteLastPathComponent() }
        return TicketsScreenGuardTests.code(try String(contentsOf: url.appendingPathComponent(relative), encoding: .utf8))
    }

    private static let desk = "Sources/AgencyUI/Desk/DeskScreen.swift"

    private static let lines: [(file: String, code: String, why: String)] = [
        (desk, "open.name(id, among: store.items) openItemID = nil", "the desk takes the request the router holds as one named from outside, knowing whether it is in the inbox"),
        (desk, "if let words = open.missingWords(isUnread: store.isReadFailing) { Text(words)", "the inbox says why a named request did not open"),
        (desk, ".onChange(of: store.items) { keepOpen() }", "a change of the inbox's items settles what is open"),
        (desk, ".onChange(of: store.readEnd) { keepOpen() }", "the end of a read settles what is open: a request the read ended without is let go of then, not before"),
        (desk, "open.keep(among: store.items, isReadEnded: store.hasReadEnded)", "what is open is kept while a read is under way, with what the desk knows of it"),
        (desk, "if id != nil, open.isAbsent(from: store.items), store.hasReadEnded { Task { await reload() } }", "a tap on the desk for a request newer than its last read asks for a read"),
    ]

    @Test("the desk gives the selection what it decides with")
    func deskWiring() throws {
        for line in Self.lines {
            #expect(try Self.code(line.file).contains(line.code), Comment(rawValue: "\(line.file): \(line.code) (\(line.why))"))
        }
    }

    @Test("the desk does not keep what is open by the items alone")
    func notByItemsAlone() throws {
        #expect(!(try Self.code(Self.desk).contains("open.keep(among: items)")), "a read in progress shows the teams that have answered, which are not all of them")
    }
}
