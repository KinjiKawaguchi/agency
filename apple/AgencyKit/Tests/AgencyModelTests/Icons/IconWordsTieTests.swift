@testable import AgencyModel
import Foundation
import Testing

/// The icons' words are the web's, letter for letter: each is read from `web/src/i18n/ja/icons.ts`, so that a change on either side fails here, and an icon or a state
/// mark the web names that the app does not fails here until it is compared. The sheet's own titles are compared with the app's words by `IconSheetTests`.
@Suite("The icons' words are the web's")
struct IconWordsTieTests {
    /// The web names the talk icon by a constant (`[TALK_ICON]`), which is `chat`; the reading of its file takes a key as written.
    private static func web() throws -> WebWords {
        let file = URL(fileURLWithPath: #filePath)
        var root = file
        for _ in 0..<6 { root.deleteLastPathComponent() }
        let source = try String(contentsOf: root.appendingPathComponent("web/src/i18n/ja/icons.ts"), encoding: .utf8)
        return try WebWords(source: source.replacingOccurrences(of: "[TALK_ICON]", with: "chat"))
    }

    @Test("the word of each adopted icon is the web's")
    func iconWords() throws {
        let web = try Self.web()
        for name in IconName.adopted {
            let word = try #require(web.text("words.\(name.rawValue)"), "the web has no word for \(name)")
            #expect(Ja.Icon.word(name) == word, "\(name): the app says \(Ja.Icon.word(name)), the web says \(word)")
        }
    }

    @Test("the word of each state mark is the web's")
    func stateWords() throws {
        let web = try Self.web()
        for mark in StateMarkName.allCases {
            let word = try #require(web.text("states.\(mark.rawValue)"), "the web has no word for \(mark)")
            #expect(Ja.Icon.word(mark) == word, "\(mark): the app says \(Ja.Icon.word(mark)), the web says \(word)")
        }
    }

    @Test("the web names no icon or state mark that the app does not compare, and the app compares none that the web has dropped")
    func nothingUnseen() throws {
        let web = try Self.web()
        let compared = Set(IconName.adopted.map { "words.\($0.rawValue)" } + StateMarkName.allCases.map { "states.\($0.rawValue)" })
        #expect(Set(web.entries.keys) == compared, "the web only: \(Set(web.entries.keys).subtracting(compared).sorted()); the app only: \(compared.subtracting(Set(web.entries.keys)).sorted())")
    }
}
