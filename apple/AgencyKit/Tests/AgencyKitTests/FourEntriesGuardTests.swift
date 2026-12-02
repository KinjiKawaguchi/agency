import Foundation
import Testing

/// The app has four entries (agency#1575): the inbox, the talk with agents, the organization and the settings. The router and the order are tested in `AgencyModel`; the lines that
/// draw the entries and that lead a tap on a card or a command of the Mac to the right one are in SwiftUI views of the app, which no test here compiles, so the source is read here,
/// as `ReplyOpensConversationGuardTests` does.
@Suite("The app has four entries")
struct FourEntriesGuardTests {
    private static func rootURL(from file: String = #filePath) -> URL {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return url
    }

    private static func read(_ path: String) throws -> String {
        TicketsScreenGuardTests.code(try String(contentsOf: rootURL().appendingPathComponent(path), encoding: .utf8))
    }

    static let required: [(file: String, code: String, why: String)] = [
        ("Shared/Shell/ShellScreen.swift", "case .talk: TalkScreen(talk: talkKit,", "the talk entry is the talk screen"),
        ("Shared/Shell/ShellScreen.swift", "case .settings: SettingsEntry(", "the settings entry is the settings, no sheet"),
        ("Shared/Shell/ShellScreen.swift", "onOpenConversation: { model.router.showConversation($0) }", "a talk bubble on a card shows the conversation in the talk entry"),
        ("Shared/Shell/ShellScreen.swift", "extraPage: { organizationPage($0) }", "the team overview and the results are pages of the organization"),
        ("Shared/Shell/ShellScreen.swift", "case .overview: AnyView(OverviewScreen(", "the team overview is still reachable"),
        ("Shared/Shell/ShellScreen.swift", "case .results: AnyView( ResultsScreen(", "the results are still reachable"),
        ("App/Native/HomeShell.swift", "TabView(selection: Bindable(model.router).tab) { ForEach(model.router.availableTabs, id: \\.self)", "the iPhone's tab bar is the router's entries"),
        ("Mac/HomeShell.swift", "List(model.router.availableTabs, id: \\.self, selection: Bindable(model.router).tab)", "the Mac's sidebar is the router's entries"),
        ("Mac/SettingsCommand.swift", "model?.router.openSettings()", "the command of the app menu shows the settings entry"),
        ("Shared/Shell/ShellModel.swift", "router.closeSettings()", "a node that is switched or left closes the settings"),
    ]

    /// What the app never says again: a sheet for the settings, a gear on the desk or in the toolbar.
    static let forbidden: [(file: String, code: String, why: String)] = [
        ("Shared/Shell/ShellChrome.swift", ".sheet(isPresented:", "the settings are an entry, not a sheet"),
        ("Shared/Shell/ShellModel.swift", "showsSettings", "there is no sheet to show"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", "gearshape", "the gear on the desk is gone: the settings are an entry"),
        ("Mac/HomeShell.swift", "gearshape", "the sidebar has the settings as an entry, no gear in the toolbar"),
    ]

    static func missing(in files: [String: String]) -> [String] {
        required.filter { !(files[$0.file] ?? "").contains($0.code) }.map { "\($0.file): \($0.code) (\($0.why))" }
    }

    static func present(in files: [String: String]) -> [String] {
        forbidden.filter { (files[$0.file] ?? "").contains($0.code) }.map { "\($0.file): \($0.code) (\($0.why))" }
    }

    private static func files() throws -> [String: String] {
        var files: [String: String] = [:]
        for path in Set(required.map(\.file) + forbidden.map(\.file)) { files[path] = try read(path) }
        return files
    }

    @Test("every line that draws the four entries and leads to them is in the app")
    func wired() throws {
        let files = try Self.files()
        #expect(Self.missing(in: files).isEmpty, Comment(rawValue: Self.missing(in: files).joined(separator: "\n")))
    }

    @Test("the app has no sheet for the settings and no gear")
    func noSheet() throws {
        let files = try Self.files()
        #expect(Self.present(in: files).isEmpty, Comment(rawValue: Self.present(in: files).joined(separator: "\n")))
    }

    @Test("the scan sees a file that misses a line or has a forbidden one, and not a line in a comment")
    func scanSees() {
        let complete = Dictionary(grouping: Self.required, by: \.file).mapValues { $0.map(\.code).joined(separator: " ") }
        #expect(Self.missing(in: complete).isEmpty)
        for line in Self.required {
            var without = complete
            without[line.file] = complete[line.file]?.replacingOccurrences(of: line.code, with: "")
            #expect(Self.missing(in: without).count >= 1, Comment(rawValue: "removing \(line.code) is seen"))
        }
        var commented = complete
        commented["Shared/Shell/ShellScreen.swift"] = TicketsScreenGuardTests.code("// case .talk: TalkScreen(talk: talkKit,")
        #expect(Self.missing(in: commented).count == Self.required.filter { $0.file == "Shared/Shell/ShellScreen.swift" }.count, "a comment is none of the lines")
        #expect(Self.present(in: ["Mac/HomeShell.swift": "Button(\"x\", systemImage: \"gearshape\")"]) == ["Mac/HomeShell.swift: gearshape (the sidebar has the settings as an entry, no gear in the toolbar)"])
        #expect(Self.present(in: ["Mac/HomeShell.swift": "// gearshape"].mapValues(TicketsScreenGuardTests.code)).isEmpty)
    }
}
