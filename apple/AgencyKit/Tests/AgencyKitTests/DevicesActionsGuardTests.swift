import Foundation
import Testing

/// The actions on the devices list (agency#4711): each is a small capsule with a hit area of 44 points, a device's id is set aside behind a long press, and the rename sheet opens with
/// its field focused. The views are SwiftUI, which no test here compiles, so the source is read, as `UnitTasksTargetGuardTests` does.
@Suite("The devices list has actions of 44 points and sets the id aside")
struct DevicesActionsGuardTests {
    private static func code(_ file: String) throws -> String {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        let text = try String(contentsOf: url.appendingPathComponent("AgencyKit/Sources/AgencyUI/\(file)"), encoding: .utf8)
        return TicketsScreenGuardTests.code(text).split(whereSeparator: \.isWhitespace).joined(separator: " ")
    }

    static let required: [(file: String, code: String, why: String)] = [
        ("SmallActionStyle.swift", ".frame(minHeight: Theme.minTarget) .contentShape(Rectangle())", "the capsule is small and the hit area around it is 44 points"),
        ("Devices/DevicesContent.swift", "Text(Ja.Devices.Remove.button) } .buttonStyle(SmallActionStyle(isDestructive: true))", "removing is a small destructive capsule"),
        ("Devices/DevicesContent.swift", "Button(Ja.Desk.close) { store.dismissRenamedNotice() }.buttonStyle(SmallActionStyle())", "closing the rename notice is a small capsule"),
        ("Devices/DevicesContent.swift", "Button(Ja.Desk.close) { store.dismissRemovedNotice() }.buttonStyle(SmallActionStyle())", "closing the removal notice is a small capsule"),
        ("Devices/DevicesContent.swift", ".contextMenu { Button(Ja.Devices.copyID) { Pasteboard.copy(row.id) } }", "the id of a device is copied from a long press on its name"),
        ("Devices/RenameDevice.swift", "Text(Ja.Devices.Rename.button) } .buttonStyle(SmallActionStyle())", "renaming is a small capsule"),
        ("Devices/RenameDevice.swift", ".onAppear { isFocused = true }", "the rename sheet opens with the keyboard on its field"),
    ]

    @Test("each of them is in the source")
    func inTheSource() throws {
        var missing: [String] = []
        for item in Self.required where !(try Self.code(item.file)).contains(item.code) { missing.append("\(item.file): \(item.why)") }
        #expect(missing.isEmpty, Comment(rawValue: missing.joined(separator: "\n")))
    }

    @Test("a row of the list does not print the device's id, and no action of the list is a footnote text button")
    func nothingLeftOver() throws {
        let content = try Self.code("Devices/DevicesContent.swift")
        #expect(!content.contains("Text(row.id)"), "the id is not on the row")
        #expect(!content.contains(".dismissRenamedNotice() }.font(.footnote)") && !content.contains(".dismissRemovedNotice() }.font(.footnote)"))
    }
}
