import Foundation
import Testing

/// A tapped reply opens the conversation it names (agency#1101). The router keeps the route and the page (tested in `AgencyModel`); the lines that take it
/// are in a SwiftUI screen and the shell, which no test here compiles. A missing line leaves a tap that does nothing visible, or a conversation that is
/// said to be gone before the list of agents has been read, and nothing else fails, so the source is read here, as `ChartFocusGuardTests` does.
@Suite("The app opens the conversation a tapped reply names")
struct ReplyOpensConversationGuardTests {
    private static func rootURL(from file: String = #filePath) -> URL {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return url
    }

    private static func read(_ path: String) throws -> String {
        TicketsScreenGuardTests.code(try String(contentsOf: rootURL().appendingPathComponent(path), encoding: .utf8))
    }

    static let required: [(file: String, code: String, why: String)] = [
        ("AgencyKit/Sources/AgencyUI/Organization/OrganizationScreen.swift", ".onChange(of: openConversation, initial: true) { _, route in guard let route else { return } conversations = [TalkTarget(org: route.org, team: route.team, talkWith: route.talkWith)] openConversation = nil }", "the screen opens the conversation the router keeps, and takes it once"),
        ("AgencyKit/Sources/AgencyUI/Organization/OrganizationScreen.swift", "} else if talk?.store.hasAnswered != true {", "before the list of agents is read the conversation is not said to be gone"),
        ("AgencyKit/Sources/AgencyUI/Organization/OrganizationScreen.swift", "_openConversation = openConversation", "the route the shell gives is the one the screen watches"),
        ("Shared/Shell/ShellScreen.swift", "openConversation: Bindable(model.router).openConversation,", "the shell gives the organization screen the router's route"),
    ]

    static func missing(in files: [String: String]) -> [String] {
        required.filter { !(files[$0.file] ?? "").contains($0.code) }.map { "\($0.file): \($0.code) (\($0.why))" }
    }

    @Test("every line that takes a tapped reply to its conversation is in the app")
    func wired() throws {
        var files: [String: String] = [:]
        for path in Set(Self.required.map(\.file)) { files[path] = try Self.read(path) }
        #expect(Self.missing(in: files).isEmpty, Comment(rawValue: Self.missing(in: files).joined(separator: "\n")))
    }

    @Test("the scan sees a file that misses a line, and not a line in a comment")
    func scanSees() {
        let complete = Dictionary(grouping: Self.required, by: \.file).mapValues { $0.map(\.code).joined(separator: " ") }
        #expect(Self.missing(in: complete).isEmpty)
        for line in Self.required {
            var without = complete
            without[line.file] = complete[line.file]?.replacingOccurrences(of: line.code, with: "")
            #expect(Self.missing(in: without).count >= 1, Comment(rawValue: "removing \(line.code) is seen"))
        }
        var commented = complete
        commented["Shared/Shell/ShellScreen.swift"] = TicketsScreenGuardTests.code("// openConversation: Bindable(model.router).openConversation,")
        #expect(Self.missing(in: commented).count == 1, "a line in a comment is not the line")
    }
}
