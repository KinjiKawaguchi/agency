import Foundation
import Testing

/// The settings follow the flat rules (agency#1626): the list is rows under headings with a hairline above each, the open row a rule and a light fill, and nothing in
/// the settings' sources draws a frame, a fill or a corner of its own. The sources are read, as `TicketsScreenGuardTests` does.
@Suite("The settings are flat")
struct SettingsFlatGuardTests {
    /// Every source of the settings: the screen and the screens of its rows in `Settings/`, the entry that assembles them, the home nodes' blocks, and the sections the rows draw.
    private static let sources = [
        "AgencyKit/Sources/AgencyUI/Settings/SettingsScreen.swift",
        "AgencyKit/Sources/AgencyUI/Settings/SettingsPage.swift",
        "AgencyKit/Sources/AgencyUI/Settings/SettingsPages.swift",
        "AgencyKit/Sources/AgencyUI/Settings/MembersSettingsPage.swift",
        "AgencyKit/Sources/AgencyUI/Settings/SeatClaimViews.swift",
        "AgencyKit/Sources/AgencyUI/Settings/HistorySettingsPage.swift",
        "AgencyKit/Sources/AgencyUI/Settings/PluginsSettingsPage.swift",
        "AgencyKit/Sources/AgencyUI/Settings/VoiceLanguageTabs.swift",
        "AgencyKit/Sources/AgencyUI/News/NotificationSettingsSections.swift",
        "AgencyKit/Sources/AgencyUI/Funding/NodeSubscriptionsSection.swift",
        "Shared/Native/SettingsEntry.swift",
        "Shared/Native/HomeNodeSwitcherSections.swift",
    ]

    private static func code(_ path: String, from file: String = #filePath) throws -> String {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return TicketsScreenGuardTests.code(try String(contentsOf: url.appendingPathComponent(path), encoding: .utf8))
    }

    /// What a framed or filled section is drawn with.
    static let framing = ["RoundedRectangle", "Theme.card,", ".stroke(", ".cornerRadius(", ".shadow(", "Divider()", "GroupBox", ".listRowBackground(", ".listStyle(", ".formStyle("]

    /// What a grouped form is made of: its `Form` and its `Section`, which the platform draws as cards (a name that ends in `Section` is not one).
    static let grouped = [#"\bForm\s*[({]"#, #"\bSection\s*[({]"#]

    /// What the code says where it draws the first of `words`, or nothing.
    static func drawn(in code: String) -> [String] {
        framing.filter { code.contains($0) } + grouped.filter { code.range(of: $0, options: .regularExpression) != nil }
    }

    @Test("no source of the settings draws a frame, a fill, a corner, a shadow, a divider or a grouped form of its own")
    func nothingFramed() throws {
        for path in Self.sources {
            let found = Self.drawn(in: try Self.code(path))
            #expect(found.isEmpty, Comment(rawValue: "\(path) draws \(found.joined(separator: ", "))"))
        }
    }

    @Test("the scan sees a form, a section, a frame and a fill, and not a section whose name only ends in Section")
    func scanSees() {
        #expect(!Self.drawn(in: "Form { Text(x) }").isEmpty)
        #expect(!Self.drawn(in: "Section(header: Text(x)) { }").isEmpty)
        #expect(!Self.drawn(in: "Section { Text(x) }").isEmpty)
        #expect(!Self.drawn(in: ".background(Theme.card, in: x)").isEmpty)
        #expect(!Self.drawn(in: "RoundedRectangle(cornerRadius: 4)").isEmpty)
        #expect(Self.drawn(in: "NodeSpeedSection(store: nodeSpeed) NodeSubscriptionsSection(store: s) SettingsBlock { }").isEmpty)
    }

    @Test("the list is rows with a hairline above and a rule and a light fill when open, and has no title over it")
    func listIsRows() throws {
        let code = try Self.code("AgencyKit/Sources/AgencyUI/Settings/SettingsScreen.swift")
        #expect(code.contains(".card(selected: isSelected)"), "a row is a flat row that can be the open one")
        #expect(!code.contains("Text(Ja.Settings.title)"), "the list starts with its first group")
        #expect(code.contains(".navigationTitle(Ja.Settings.title) #if os(iOS)"), "the list has a title, which the way back of a page says; its bar is drawn only with the button that closes the settings")
        #expect(code.contains(".environment(\\.isSettingsPageStacked, true)"), "a page on the stack knows that its bar says its name")
        #expect(code.contains("if !isStacked { Text(Ja.Settings.title(of: row)).font(.title2.bold()).wrapping() }"), "and its head does not say the name again")
        #expect(code.contains(".toolbar(onClose == nil ? .hidden : .automatic, for: .navigationBar)"), "the bar stays only for the button that closes the settings, and goes without one")
        #expect(code.contains("ToolbarItem(placement: .cancellationAction) { Button(Ja.Desk.close, action: onClose) }"), "the button is there when the settings are in a sheet")
    }
}
