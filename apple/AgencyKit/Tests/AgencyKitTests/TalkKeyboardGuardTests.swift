import Foundation
import Testing

/// The keyboard of the Talk screen can be taken away: a drag of the message list dismisses it, and a tap on the list takes the focus from the field. What is written stays in the
/// store's draft, which neither touches. The sources are read because the screens are compiled only where SwiftUI is.
@Suite("The keyboard of the Talk screen can be dismissed")
struct TalkKeyboardGuardTests {
    private static func code(_ relative: String, from file: String = #filePath) throws -> String {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<3 { url.deleteLastPathComponent() }
        return TicketsScreenGuardTests.code(try String(contentsOf: url.appendingPathComponent(relative), encoding: .utf8))
    }

    private static let screen = "Sources/AgencyUI/Talk/ConversationScreen.swift"
    private static let composer = "Sources/AgencyUI/Talk/Composer.swift"

    private static let lines: [(file: String, code: String, why: String)] = [
        (screen, ".scrollDismissesKeyboard(.interactively)", "a drag of the message list down dismisses the keyboard"),
        (screen, ".simultaneousGesture(TapGesture().onEnded { isComposerFocused = false })", "a tap on the list takes the focus from the field, and a button in the list still takes its own tap"),
        (screen, "Composer(store: store, access: access, voice: voice, isFieldFocused: $isComposerFocused)", "the screen holds whether the field has the keyboard, and gives it to the composer"),
        (composer, ".focused($isFocused)", "the field takes and gives up the focus"),
        (composer, ".onChange(of: isFieldFocused) { _, focused in isFocused = focused }", "what the screen sets reaches the field"),
        (composer, ".onChange(of: isFocused) { _, focused in isFieldFocused = focused }", "what the person does in the field reaches the screen"),
        (composer, "focusAcrossSigning = .sending(fieldFocused: isFocused) Task { await store.send() }", "the send keeps whether the field had the keyboard before the signing takes it"),
        (composer, "if focusAcrossSigning.refocuses(isSigning: signing) { isFocused = true }", "the field gets the keyboard back once the signing ends, so that the next line needs no tap"),
    ]

    @Test("the screen takes the keyboard away on a drag and on a tap, and the field follows")
    func wired() throws {
        for line in Self.lines {
            #expect(try Self.code(line.file).contains(line.code), Comment(rawValue: "\(line.file): \(line.code) (\(line.why))"))
        }
    }

    @Test("dismissing sets only the focus: the draft and the send are not touched by it")
    func draftIsKept() throws {
        let screen = try Self.code(Self.screen)
        for forbidden in ["draft =", "draft.removeAll", "store.send(", "isSigning = "] {
            #expect(!screen.contains(forbidden), Comment(rawValue: "the screen's dismissal touches \(forbidden)"))
        }
        #expect(try Self.code(Self.composer).contains("Task { await store.send() }"), "the send button sends as before")
    }
}
