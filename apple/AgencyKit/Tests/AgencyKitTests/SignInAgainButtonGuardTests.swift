import Foundation
import Testing

/// "Sign in again" is the only way back when a sign-in has ended, so each screen that draws it draws it as a plain button wired to the screen's action, with nothing in its own
/// view that disables it or keeps a press from reaching it, and each entry of the app gives the screens the one action that starts the sign-in.
@Suite("Every screen that says the sign-in ended draws the button that signs in again, enabled and wired")
struct SignInAgainButtonGuardTests {
    private static func code(_ path: String, from file: String = #filePath) throws -> String {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        let text = try String(contentsOf: url.appendingPathComponent(path), encoding: .utf8)
        return text.split(separator: "\n", omittingEmptySubsequences: false)
            .filter { !$0.trimmingCharacters(in: .whitespaces).hasPrefix("//") }
            .joined(separator: " ")
            .split(whereSeparator: \.isWhitespace).joined(separator: " ")
    }

    private static let screens = [
        "AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift",
        "AgencyKit/Sources/AgencyUI/Talk/TalkPage.swift",
        "AgencyKit/Sources/AgencyUI/Talk/ConversationScreen.swift",
        "AgencyKit/Sources/AgencyUI/OrgUnits/UnitsPage.swift",
        "AgencyKit/Sources/AgencyUI/OrgUnits/UnitTasksTab.swift",
        "AgencyKit/Sources/AgencyUI/OrgUnits/UnitBudgetTab.swift",
        "AgencyKit/Sources/AgencyUI/OrgUnits/UnitResultsTab.swift",
    ]

    @Test("each draws a prominent button of the action it was given, and no press is taken or switched off on that line")
    func drawn() throws {
        for path in Self.screens {
            let source = try Self.code(path)
            let button = "Button(Ja.Desk.signInAgain, action: onSignInAgain).buttonStyle(.borderedProminent)"
            let range = try #require(source.range(of: button), "\(path) draws the button")
            let after = source[range.upperBound...].prefix(40)
            #expect(!after.contains(".disabled"), "\(path): the button is not switched off")
            #expect(!after.contains("allowsHitTesting"), "\(path): the button takes its presses")
            #expect(!source.contains("signInAgain, action: {}"), "\(path): the action is not an empty one")
        }
    }

    @Test("the app gives every screen the one action that runs the sign-in")
    func wired() throws {
        let shell = try Self.code("Shared/Shell/ShellScreen.swift")
        #expect(shell.contains("onSignInAgain: signInAgain"))
        #expect(shell.contains("private func signInAgain() { Task { await session.signInAgain() } }"))
        #expect(shell.components(separatedBy: "onSignInAgain: signInAgain").count - 1 >= 3, "the desk, the talk and the organization")
    }

    @Test("a press runs the sign-in, and says why when it cannot start one")
    func answers() throws {
        let session = try Self.code("Shared/Native/NativeSession.swift")
        #expect(session.contains("case .unavailable: signInProblem = Ja.Desk.signInUnavailable"))
        #expect(session.contains("case .noWindow: signInProblem = Ja.Desk.signInNoWindow"))
    }
}
