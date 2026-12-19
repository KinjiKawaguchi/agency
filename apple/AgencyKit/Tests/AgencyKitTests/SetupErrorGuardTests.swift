import Foundation
import Testing

/// The first screen's error is a notice that goes away on the first edit and is announced (agency#4704). The first screen is in the app target, which no test compiles, so the sources
/// are read, as `JapaneseScreensGuardTests` does.
@Suite("The first screen's error is a notice")
struct SetupErrorGuardTests {
    private static func code(_ file: String) throws -> String {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        let text = try String(contentsOf: url.appendingPathComponent(file), encoding: .utf8)
        return TicketsScreenGuardTests.code(text).split(whereSeparator: \.isWhitespace).joined(separator: " ")
    }

    static let required: [(file: String, code: String, why: String)] = [
        ("Shared/SetupView.swift", "if let errorMessage { ErrorNotice(errorMessage) }", "a refused address is a notice"),
        ("Shared/SetupView.swift", ".onChange(of: input) { errorMessage = nil }", "the notice goes away on the first edit"),
        ("AgencyKit/Sources/AgencyUI/ErrorNotice.swift", ".notice(Theme.danger)", "the notice has the failure's rule"),
        ("AgencyKit/Sources/AgencyUI/ErrorNotice.swift", ".onAppear { AccessibilityNotification.Announcement(words).post() }", "VoiceOver is told when it appears"),
        ("AgencyKit/Sources/AgencyUI/ErrorNotice.swift", ".onChange(of: words) { _, changed in AccessibilityNotification.Announcement(changed).post() }", "and when its words change"),
    ]

    @Test("each of them is in the source")
    func inTheSource() throws {
        var missing: [String] = []
        for item in Self.required where !(try Self.code(item.file)).contains(item.code) { missing.append("\(item.file): \(item.why)") }
        #expect(missing.isEmpty, Comment(rawValue: missing.joined(separator: "\n")))
    }

    @Test("the first screen draws no red footnote of its own")
    func noRedText() throws {
        let code = try Self.code("Shared/SetupView.swift")
        #expect(!code.contains(".foregroundStyle(.red)"), "SetupView.swift colours its error by hand")
    }
}
