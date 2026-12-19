import Foundation
import Testing

@Suite("The inbox's keys are bound where the owner points, and not while a text field has the focus")
struct DeskKeysGuardTests {
    private func code(_ file: String) throws -> String {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        let text = try String(contentsOf: url.appendingPathComponent("AgencyKit/Sources/AgencyUI/\(file)"), encoding: .utf8)
        return TicketsScreenGuardTests.code(text).split(whereSeparator: \.isWhitespace).joined(separator: " ")
    }

    private static let rows: [(file: String, line: String, why: String)] = [
        ("Desk/DeskScreen.swift", "if !typing.isTyping { ZStack {", "the list's keys are not bound while a text field has the focus"),
        ("Desk/DeskScreen.swift", "Button(Ja.InboxItem.nextRequest) { step(1) }.keyboardShortcut(\"j\", modifiers: [])", "j opens the next request"),
        ("Desk/DeskScreen.swift", "Button(Ja.InboxItem.previousRequest) { step(-1) }.keyboardShortcut(\"k\", modifiers: [])", "k opens the previous request"),
        ("Desk/DeskScreen.swift", "if open.itemID != nil { Button(Ja.InboxItem.closeRequest) { open.select(nil, among: store.items) }.keyboardShortcut(.escape, modifiers: []) }", "Escape closes the request that is open"),
        ("Desk/DeskScreen.swift", ".environment(\\.typing, typing) .background { keys }", "the keys stand outside the stack"),
        ("Desk/DecideBox.swift", "key: DeskKeys.pickKey(at: index)", "the options are numbered by their place"),
        ("Desk/OptionCard.swift", ".pickedByKey(key, label: option.text, isBound: DeskKeys.bindsOptionKeys(isTyping: typing?.isTyping == true, isBehindSheet: isBehindSheet))", "an option's key is bound by the box in front only, and not while a text field has the focus"),
        ("Desk/RequestDetailScreen.swift", ".environment(\\.isBehindSheet, sheet != nil) .sheet(item: $sheet) { sheetContent($0) }", "the page's box knows that a sheet is up over it"),
        ("Desk/RequestDetailScreen.swift", ".environment(\\.isBehindSheet, false) .navigationTitle(Ja.InboxItem.sheetTitle)", "the box in the sheet is the one in front"),
        ("Desk/DecideBox.swift", "if let key, isBound { keyboardShortcut(KeyEquivalent(key), modifiers: [])", "the key is the shortcut of the option's button"),
        ("Desk/PlacePickerView.swift", ".focused($isFocused) .reportsTyping(isFocused, to: typing)", "the note tells the inbox that it has the focus"),
        ("Inbox/InboxFilters.swift", ".focused($isSearchFocused).reportsTyping(isSearchFocused, to: typing)", "the search field tells the inbox that it has the focus"),
    ]

    @Test("every line that binds a key is there")
    func rowsAreThere() throws {
        var missing: [String] = []
        for row in Self.rows where !(try code(row.file)).contains(row.line) { missing.append("\(row.file): \(row.why)") }
        #expect(missing.isEmpty, "\(missing)")
    }
}
