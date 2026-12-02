import Foundation
import Testing

/// The settings follow the flat rules (agency#1626): the list is rows under headings with a hairline above each, the open row a rule and a light fill, and nothing in
/// the settings' sources draws a frame, a fill or a corner of its own. The sources are read, as `TicketsScreenGuardTests` does.
@Suite("The settings are flat")
struct SettingsFlatGuardTests {
    private static let sources = [
        "AgencyKit/Sources/AgencyUI/Settings/SettingsScreen.swift",
        "Shared/Native/SettingsEntry.swift",
    ]

    private static func code(_ path: String, from file: String = #filePath) throws -> String {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return TicketsScreenGuardTests.code(try String(contentsOf: url.appendingPathComponent(path), encoding: .utf8))
    }

    /// What a framed or filled section is drawn with.
    static let framing = ["RoundedRectangle", "Theme.card,", ".stroke(", ".cornerRadius(", ".shadow(", "Divider()"]

    @Test("no source of the settings draws a frame, a fill, a corner, a shadow or a divider of its own")
    func nothingFramed() throws {
        for path in Self.sources {
            let code = try Self.code(path)
            for word in Self.framing {
                #expect(!code.contains(word), Comment(rawValue: "\(path) draws \(word)"))
            }
        }
    }

    @Test("the list is rows with a hairline above and a rule and a light fill when open, and has no title over it")
    func listIsRows() throws {
        let code = try Self.code(Self.sources[0])
        #expect(code.contains(".card(selected: isSelected)"), "a row is a flat row that can be the open one")
        #expect(!code.contains("Text(Ja.Settings.title)"), "the list starts with its first group")
        #expect(!code.contains(".navigationTitle(Ja.Settings.title)"), "and the bar over it has no title")
        #expect(code.contains(".toolbar(onClose == nil ? .hidden : .automatic, for: .navigationBar)"), "the bar stays only for the button that closes the settings, and goes without one")
        #expect(code.contains("ToolbarItem(placement: .cancellationAction) { Button(Ja.Desk.close, action: onClose) }"), "the button is there when the settings are in a sheet")
    }
}
