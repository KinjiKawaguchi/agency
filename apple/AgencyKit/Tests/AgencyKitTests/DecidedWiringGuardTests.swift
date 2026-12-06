import Foundation
import Testing

/// What a kept decision says of its state is tested in `AgencyModel` (`DecidedRow.details`, `DecidedPause`), where it is tied to the web's words. The lines that draw it are
/// SwiftUI that no test here compiles: without them a row says nothing of its state, or says the sign-in once for each row, and nothing else fails. So the sources are read.
@Suite("The rows of what was decided draw what the model says")
struct DecidedWiringGuardTests {
    private static func code(_ path: String) throws -> String {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        let source = try String(contentsOf: url.appendingPathComponent(path), encoding: .utf8)
        return TicketsScreenGuardTests.code(source).split(whereSeparator: \.isWhitespace).joined(separator: " ")
    }

    private static let pins: [(file: String, snippet: String, reason: String)] = [
        ("AgencyKit/Sources/AgencyUI/Inbox/DecidedRowsView.swift", "let pause = DecidedPause(isSignInEnded: isSignInEnded, rows: rows)", "the pause is worked out once for the group, from the rows it draws"),
        ("AgencyKit/Sources/AgencyUI/Inbox/DecidedRowsView.swift", "if let head = pause.headLine { Text(head)", "several decisions that wait for the sign-in say it once, at the head of the group"),
        ("AgencyKit/Sources/AgencyUI/Inbox/DecidedRowsView.swift", "row.details(at: now, pause: pause)", "each row draws the lines the model gives it, and no sentence of its own"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxPile.swift", "isSignInEnded: isSignInEnded, onSendAgain: onSendAgain", "the pile hands the group whether the sign-in is gone"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", "isSignInEnded: store.outbox.needsSignIn", "the desk tells the group when the outbox waits for the sign-in"),
    ]

    @Test("each line that draws a state of a kept decision is where it must be")
    func drawn() throws {
        for pin in Self.pins {
            #expect(try Self.code(pin.file).contains(pin.snippet), Comment(rawValue: "\(pin.file): \(pin.snippet): \(pin.reason)"))
        }
    }

    @Test("the desk does not say the sign-in once more above the list: the group of decisions says it")
    func noSecondSentence() throws {
        #expect(!(try Self.code("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift")).contains("Ja.Outbox.signInEndedUnsent"))
    }

    @Test("a line in a comment is not the line")
    func commentIsNotTheLine() {
        #expect(!TicketsScreenGuardTests.code("// row.details(at: now, pause: pause)").contains("row.details("))
    }
}
